//! Built-in starter maps shown on the Home dashboard.

use crate::{CoreError, MindMap};

type Branch = (&'static str, &'static [&'static str]);

/// (id, root title, [(branch title, [leaf titles])]); titles are English starter text.
pub const TEMPLATES: &[(&str, &str, &[Branch])] = &[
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
    build().ok()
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
