//! Built-in starter maps shown on the Home dashboard.

use crate::{CoreError, MindMap, Status};

type Branch = (&'static str, &'static [&'static str]);

/// (id, root title, [(branch title, [leaf titles])]); titles are English starter text.
pub const TEMPLATES: &[(&str, &str, &[Branch])] = &[
    (
        "blueprint",
        "Product Blueprint",
        &[
            (
                "Core Engine",
                &["Infinite canvas", "Auto-layout", "Offline-first DB"],
            ),
            ("Design System", &["Theme framework", "Node styles"]),
            ("AI Module", &["Smart grouping", "Prompt suggestions"]),
            ("Go-To-Market", &["Beta launch", "Community"]),
            ("Data & Security", &["Encryption", "Metrics"]),
        ],
    ),
    (
        "project",
        "Project Plan",
        &[
            ("Goals", &["Objective", "Success metrics"]),
            ("Milestones", &["Kickoff", "Beta", "Launch"]),
            ("Team", &["Owner", "Reviewers"]),
            ("Risks", &["Scope creep", "Deadlines"]),
        ],
    ),
    (
        "meeting",
        "Meeting Notes",
        &[
            ("Agenda", &["Topic 1", "Topic 2"]),
            ("Decisions", &["Decision"]),
            ("Action items", &["Task", "Owner", "Due date"]),
        ],
    ),
    (
        "brainstorm",
        "Brainstorm",
        &[
            ("Ideas", &["Idea A", "Idea B"]),
            ("Questions", &["What is unknown?"]),
            ("Next steps", &["Pick one idea"]),
        ],
    ),
];

/// Builds the template with the given id, or `None` if there is no such template.
#[must_use]
pub fn build_template(id: &str) -> Option<MindMap> {
    let &(_, root, branches) = TEMPLATES.iter().find(|t| t.0 == id)?;
    let build = || -> Result<MindMap, CoreError> {
        let mut map = MindMap::new(root)?;
        let top = map.root();
        for &(branch, leaves) in branches {
            let b = map.add_child(top, branch)?;
            for &leaf in leaves {
                map.add_child(b, leaf)?;
            }
        }
        Ok(map)
    };
    let mut map = build().ok()?;
    if id == "blueprint" {
        decorate_blueprint(&mut map);
    }
    Some(map)
}

/// Status, priority, tags, a boundary and a subtitle so the blueprint shows every canvas feature.
fn decorate_blueprint(map: &mut MindMap) {
    let find = |m: &MindMap, title: &str| m.topics_iter().find(|t| t.title == title).map(|t| t.id);
    let _ = map.set_note(0, "Core strategy & roadmap");
    let marks: &[(&str, Option<Status>, Option<u8>, &str)] = &[
        ("Infinite canvas", Some(Status::Done), Some(0), ""),
        ("Auto-layout", Some(Status::InProgress), Some(1), ""),
        ("Offline-first DB", Some(Status::Done), Some(1), ""),
        ("Theme framework", Some(Status::Done), None, ""),
        ("Node styles", Some(Status::InProgress), Some(1), ""),
        ("Beta launch", Some(Status::Todo), None, "Q2 milestone"),
        ("Encryption", Some(Status::Todo), None, "security"),
    ];
    for &(title, status, priority, tag) in marks {
        if let Some(id) = find(map, title) {
            let _ = map.set_status(id, status);
            let _ = map.set_priority(id, priority);
            let _ = map.set_tags(id, tag);
        }
    }
    if let Some(id) = find(map, "AI Module") {
        let _ = map.set_boundary(id, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_every_template_builds_and_unknown_id_is_none() {
        for (id, root, branches) in TEMPLATES {
            let m = build_template(id).expect("template builds");
            assert_eq!(m.get(m.root()).map(|t| t.title.as_str()), Some(*root));
            assert_eq!(
                m.get(m.root()).map(|t| t.children.len()),
                Some(branches.len())
            );
        }
        assert!(build_template("nope").is_none());
    }
}
