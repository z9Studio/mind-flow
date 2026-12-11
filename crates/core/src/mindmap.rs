//! Mind map tree: topics with stable ids, edits that keep the tree valid, and JSON persistence.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{CoreError, MAX_TITLE_LEN};

/// Stable identifier of a [`Topic`]; never reused within one map.
pub type TopicId = u64;

/// One node of the map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Topic {
    pub id: TopicId,
    pub title: String,
    pub parent: Option<TopicId>,
    pub children: Vec<TopicId>,
    pub collapsed: bool,
    /// Palette index overriding the branch colour; `None` inherits from the branch.
    #[serde(default)]
    pub color: Option<u8>,
    /// Priority 0 (P0, most urgent) to [`MAX_PRIORITY`]; `None` for unset.
    #[serde(default)]
    pub priority: Option<u8>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub status: Option<Status>,
    /// Draws a dashed region around this topic and its subtree.
    #[serde(default)]
    pub boundary: bool,
    /// Node style preset, 0..=[`MAX_STYLE`].
    #[serde(default)]
    pub style: u8,
    #[serde(default)]
    pub assignee: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// First day of the topic's schedule, in days since 1970-01-01.
    #[serde(default)]
    pub start: Option<i32>,
    /// Last day (inclusive); with only one of `start`/`end` set the topic is a one-day milestone.
    #[serde(default)]
    pub end: Option<i32>,
}

/// Task state of a topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Todo,
    InProgress,
    Done,
}

pub const MAX_STYLE: u8 = 3;
pub const MAX_PRIORITY: u8 = 3;
pub const MAX_NOTE_LEN: usize = 10_000;
pub const MAX_ASSIGNEE_LEN: usize = 60;
pub const MAX_TAGS: usize = 12;
pub const MAX_TAG_LEN: usize = 24;
/// Layout and undo copy the whole map, so cap it: a hostile or runaway file must not hang the app.
pub const MAX_TOPICS: usize = 100_000;
/// Version of the saved JSON; bump it when a change would make old readers misread a file.
const FORMAT_VERSION: u32 = 1;

fn format_version() -> u32 {
    FORMAT_VERSION
}

/// A rooted tree of topics. All edits go through methods so the tree stays consistent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindMap {
    /// Files written before versioning have none and are version 1.
    #[serde(default = "format_version")]
    version: u32,
    topics: BTreeMap<TopicId, Topic>,
    root: TopicId,
    next_id: TopicId,
}

fn clean_title(title: &str) -> Result<String, CoreError> {
    let t = title.trim();
    if t.is_empty() {
        return Err(CoreError::Validation(
            "topic title cannot be empty".to_owned(),
        ));
    }
    if t.chars().count() > MAX_TITLE_LEN {
        return Err(CoreError::Validation(format!(
            "topic title exceeds {MAX_TITLE_LEN} characters"
        )));
    }
    Ok(t.to_owned())
}

fn not_found(id: TopicId) -> CoreError {
    CoreError::NotFound(format!("topic {id}"))
}

/// Where dragged topics land relative to a target topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropAt {
    /// As the last children of the target.
    Into(TopicId),
    /// As the siblings just before the target.
    Before(TopicId),
    /// As the siblings just after the target.
    After(TopicId),
}

impl MindMap {
    /// Creates a map holding only the central topic.
    pub fn new(root_title: &str) -> Result<Self, CoreError> {
        let root = Topic {
            id: 0,
            title: clean_title(root_title)?,
            parent: None,
            children: Vec::new(),
            collapsed: false,
            color: None,
            priority: None,
            note: String::new(),
            status: None,
            boundary: false,
            style: 0,
            assignee: String::new(),
            tags: Vec::new(),
            start: None,
            end: None,
        };
        Ok(Self {
            version: FORMAT_VERSION,
            topics: BTreeMap::from([(0, root)]),
            root: 0,
            next_id: 1,
        })
    }

    #[must_use]
    pub fn root(&self) -> TopicId {
        self.root
    }

    #[must_use]
    pub fn get(&self, id: TopicId) -> Option<&Topic> {
        self.topics.get(&id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.topics.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.topics.is_empty()
    }

    fn topic_mut(&mut self, id: TopicId) -> Result<&mut Topic, CoreError> {
        self.topics.get_mut(&id).ok_or_else(|| not_found(id))
    }

    /// Appends a new child under `parent`.
    pub fn add_child(&mut self, parent: TopicId, title: &str) -> Result<TopicId, CoreError> {
        let title = clean_title(title)?;
        if self.topics.len() >= MAX_TOPICS {
            return Err(CoreError::Validation(format!(
                "a map holds at most {MAX_TOPICS} topics"
            )));
        }
        let id = self.next_id;
        self.topic_mut(parent)?.children.push(id);
        self.next_id += 1;
        let topic = Topic {
            id,
            title,
            parent: Some(parent),
            children: Vec::new(),
            collapsed: false,
            color: None,
            priority: None,
            note: String::new(),
            status: None,
            boundary: false,
            style: 0,
            assignee: String::new(),
            tags: Vec::new(),
            start: None,
            end: None,
        };
        self.topics.insert(id, topic);
        Ok(id)
    }

    /// Inserts a new topic right after `sibling` under the same parent.
    pub fn add_sibling(&mut self, sibling: TopicId, title: &str) -> Result<TopicId, CoreError> {
        let parent = self
            .get(sibling)
            .ok_or_else(|| not_found(sibling))?
            .parent
            .ok_or_else(|| CoreError::Validation("the central topic has no siblings".to_owned()))?;
        let id = self.add_child(parent, title)?;
        let siblings = &mut self.topic_mut(parent)?.children;
        siblings.pop();
        let at = siblings
            .iter()
            .position(|&c| c == sibling)
            .map_or(siblings.len(), |p| p + 1);
        siblings.insert(at, id);
        Ok(id)
    }

    pub fn rename(&mut self, id: TopicId, title: &str) -> Result<(), CoreError> {
        let title = clean_title(title)?;
        self.topic_mut(id)?.title = title;
        Ok(())
    }

    pub fn set_color(&mut self, id: TopicId, color: Option<u8>) -> Result<(), CoreError> {
        self.topic_mut(id)?.color = color;
        Ok(())
    }

    pub fn set_priority(&mut self, id: TopicId, priority: Option<u8>) -> Result<(), CoreError> {
        if priority.is_some_and(|p| p > MAX_PRIORITY) {
            return Err(CoreError::Validation(format!(
                "priority must be at most {MAX_PRIORITY}"
            )));
        }
        self.topic_mut(id)?.priority = priority;
        Ok(())
    }

    pub fn set_note(&mut self, id: TopicId, note: &str) -> Result<(), CoreError> {
        if note.chars().count() > MAX_NOTE_LEN {
            return Err(CoreError::Validation(format!(
                "note exceeds {MAX_NOTE_LEN} characters"
            )));
        }
        note.clone_into(&mut self.topic_mut(id)?.note);
        Ok(())
    }

    pub fn set_status(&mut self, id: TopicId, status: Option<Status>) -> Result<(), CoreError> {
        self.topic_mut(id)?.status = status;
        Ok(())
    }

    pub fn set_boundary(&mut self, id: TopicId, on: bool) -> Result<(), CoreError> {
        self.topic_mut(id)?.boundary = on;
        Ok(())
    }

    pub fn set_style(&mut self, id: TopicId, style: u8) -> Result<(), CoreError> {
        if style > MAX_STYLE {
            return Err(CoreError::Validation(format!(
                "style must be 0..={MAX_STYLE}"
            )));
        }
        self.topic_mut(id)?.style = style;
        Ok(())
    }

    /// Every topic, in id order.
    pub fn topics_iter(&self) -> impl Iterator<Item = &Topic> {
        self.topics.values()
    }

    /// Tags in use with their topic counts, most used first (ties by name).
    #[must_use]
    pub fn tag_counts(&self) -> Vec<(String, usize)> {
        let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for t in self.topics.values() {
            for g in &t.tags {
                *counts.entry(g.as_str()).or_default() += 1;
            }
        }
        let mut out: Vec<(String, usize)> =
            counts.into_iter().map(|(g, n)| (g.to_owned(), n)).collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    /// Shown topics carrying `tag`, in document order.
    #[must_use]
    pub fn topics_tagged(&self, tag: &str) -> Vec<TopicId> {
        self.visible()
            .into_iter()
            .map(|(id, _)| id)
            .filter(|&id| {
                self.get(id)
                    .is_some_and(|t| t.tags.iter().any(|g| g == tag))
            })
            .collect()
    }

    /// True when the topic shows a chip row under it: a status, tags, or children with statuses.
    #[must_use]
    pub fn has_badges(&self, id: TopicId) -> bool {
        self.get(id).is_some_and(|t| {
            t.status.is_some()
                || !t.tags.is_empty()
                || t.children
                    .iter()
                    .any(|&c| self.get(c).is_some_and(|k| k.status.is_some()))
        })
    }

    /// (done, total) over the direct children of `id`.
    #[must_use]
    pub fn child_progress(&self, id: TopicId) -> (usize, usize) {
        let kids = self.get(id).map_or(&[][..], |t| &t.children[..]);
        let done = kids
            .iter()
            .filter(|&&c| self.get(c).is_some_and(|t| t.status == Some(Status::Done)))
            .count();
        (done, kids.len())
    }

    /// Whole-map completion: percent of topics that carry a status and are done; `None` if none do.
    #[must_use]
    pub fn completion_percent(&self) -> Option<u32> {
        let (mut done, mut total) = (0u32, 0u32);
        for t in self.topics.values() {
            if let Some(st) = t.status {
                total += 1;
                done += u32::from(st == Status::Done);
            }
        }
        (total > 0).then(|| done * 100 / total)
    }

    pub fn set_assignee(&mut self, id: TopicId, assignee: &str) -> Result<(), CoreError> {
        let a = assignee.trim();
        if a.chars().count() > MAX_ASSIGNEE_LEN {
            return Err(CoreError::Validation(format!(
                "assignee exceeds {MAX_ASSIGNEE_LEN} characters"
            )));
        }
        a.clone_into(&mut self.topic_mut(id)?.assignee);
        Ok(())
    }

    /// Schedules a topic; `None` for both clears it. The end may not precede the start.
    pub fn set_dates(
        &mut self,
        id: TopicId,
        start: Option<i32>,
        end: Option<i32>,
    ) -> Result<(), CoreError> {
        if matches!((start, end), (Some(s), Some(e)) if e < s) {
            return Err(CoreError::Validation(
                "the end date is before the start date".to_owned(),
            ));
        }
        let t = self.topic_mut(id)?;
        t.start = start;
        t.end = end;
        Ok(())
    }

    /// Every topic with a date, as `(id, first day, last day)`, in document order.
    /// Collapsed branches are included: a schedule does not depend on what is folded.
    #[must_use]
    pub fn scheduled(&self) -> Vec<(TopicId, i32, i32)> {
        let mut out = Vec::new();
        let mut stack = vec![self.root];
        while let Some(id) = stack.pop() {
            let Some(t) = self.topics.get(&id) else {
                continue;
            };
            if let Some(first) = t.start.or(t.end) {
                out.push((id, first, t.end.or(t.start).unwrap_or(first)));
            }
            stack.extend(t.children.iter().rev());
        }
        out
    }

    /// Replaces the tags from a comma-separated list; blanks and repeats are dropped.
    pub fn set_tags(&mut self, id: TopicId, list: &str) -> Result<(), CoreError> {
        let mut tags: Vec<String> = Vec::new();
        for tag in list.split(',').map(|t| t.trim().trim_start_matches('#')) {
            if tag.is_empty() || tags.iter().any(|t| t == tag) {
                continue;
            }
            if tag.chars().count() > MAX_TAG_LEN || tags.len() == MAX_TAGS {
                return Err(CoreError::Validation(format!(
                    "at most {MAX_TAGS} tags of {MAX_TAG_LEN} characters"
                )));
            }
            tags.push(tag.to_owned());
        }
        self.topic_mut(id)?.tags = tags;
        Ok(())
    }

    pub fn toggle_collapsed(&mut self, id: TopicId) -> Result<(), CoreError> {
        let t = self.topic_mut(id)?;
        t.collapsed = !t.collapsed;
        Ok(())
    }

    /// Deletes a topic and its whole subtree. The central topic cannot be removed.
    pub fn remove(&mut self, id: TopicId) -> Result<(), CoreError> {
        let parent = self
            .get(id)
            .ok_or_else(|| not_found(id))?
            .parent
            .ok_or_else(|| {
                CoreError::Validation("the central topic cannot be removed".to_owned())
            })?;
        self.topic_mut(parent)?.children.retain(|&c| c != id);
        let mut stack = vec![id];
        while let Some(cur) = stack.pop() {
            if let Some(t) = self.topics.remove(&cur) {
                stack.extend(t.children);
            }
        }
        Ok(())
    }

    /// Makes `id` the last child of its previous sibling (outline "indent").
    pub fn indent(&mut self, id: TopicId) -> Result<(), CoreError> {
        let parent = self.get(id).and_then(|t| t.parent).ok_or_else(|| {
            CoreError::Validation("the central topic cannot be indented".to_owned())
        })?;
        let siblings = &self.get(parent).ok_or_else(|| not_found(parent))?.children;
        let at = siblings.iter().position(|&c| c == id).unwrap_or(0);
        let prev = at
            .checked_sub(1)
            .and_then(|i| siblings.get(i).copied())
            .ok_or_else(|| {
                CoreError::Validation("no previous sibling to indent under".to_owned())
            })?;
        self.move_to(id, prev, usize::MAX)?;
        self.topic_mut(prev)?.collapsed = false;
        Ok(())
    }

    /// Moves `id` out to just after its parent (outline "outdent").
    pub fn outdent(&mut self, id: TopicId) -> Result<(), CoreError> {
        let parent = self.get(id).and_then(|t| t.parent).ok_or_else(|| {
            CoreError::Validation("the central topic cannot be outdented".to_owned())
        })?;
        let grand = self.get(parent).and_then(|t| t.parent).ok_or_else(|| {
            CoreError::Validation("top-level topics cannot be outdented".to_owned())
        })?;
        let at = self
            .get(grand)
            .and_then(|g| g.children.iter().position(|&c| c == parent))
            .map_or(usize::MAX, |i| i + 1);
        self.move_to(id, grand, at)
    }

    /// Moves `id` (with its subtree) under `new_parent` at `index` (clamped to the end).
    pub fn move_to(
        &mut self,
        id: TopicId,
        new_parent: TopicId,
        index: usize,
    ) -> Result<(), CoreError> {
        let old_parent = self
            .get(id)
            .ok_or_else(|| not_found(id))?
            .parent
            .ok_or_else(|| CoreError::Validation("the central topic cannot be moved".to_owned()))?;
        if !self.topics.contains_key(&new_parent) {
            return Err(not_found(new_parent));
        }
        // Walking up from the target must not meet `id`, or the tree would form a cycle.
        let mut cur = Some(new_parent);
        while let Some(c) = cur {
            if c == id {
                return Err(CoreError::Validation(
                    "cannot move a topic into its own subtree".to_owned(),
                ));
            }
            cur = self.topics.get(&c).and_then(|t| t.parent);
        }
        self.topic_mut(old_parent)?.children.retain(|&c| c != id);
        let kids = &mut self.topic_mut(new_parent)?.children;
        kids.insert(index.min(kids.len()), id);
        self.topic_mut(id)?.parent = Some(new_parent);
        Ok(())
    }

    /// Moves `id` next to `anchor`, as the sibling just before or after it.
    pub fn move_beside(
        &mut self,
        id: TopicId,
        anchor: TopicId,
        after: bool,
    ) -> Result<(), CoreError> {
        if id == anchor {
            return Err(CoreError::Validation(
                "a topic cannot be placed beside itself".to_owned(),
            ));
        }
        let parent = self.get(anchor).ok_or_else(|| not_found(anchor))?.parent;
        let parent = parent
            .ok_or_else(|| CoreError::Validation("the central topic has no siblings".to_owned()))?;
        // Index among the siblings once `id` has been taken out (move_to inserts after removal).
        let at = self
            .get(parent)
            .ok_or_else(|| not_found(parent))?
            .children
            .iter()
            .filter(|&&c| c != id)
            .position(|&c| c == anchor)
            .unwrap_or(0);
        self.move_to(id, parent, at + usize::from(after))
    }

    /// The topics of `ids` that are not the central topic and have no selected ancestor, in
    /// document order: moving or deleting them carries the rest of the selection along.
    #[must_use]
    pub fn top_level(&self, ids: &[TopicId]) -> Vec<TopicId> {
        let set: std::collections::HashSet<TopicId> = ids.iter().copied().collect();
        let has_selected_ancestor = |id: TopicId| {
            let mut cur = self.get(id).and_then(|t| t.parent);
            while let Some(p) = cur {
                if set.contains(&p) {
                    return true;
                }
                cur = self.get(p).and_then(|t| t.parent);
            }
            false
        };
        self.visible()
            .into_iter()
            .map(|(id, _)| id)
            .filter(|&id| set.contains(&id) && id != self.root && !has_selected_ancestor(id))
            .collect()
    }

    /// Drops every topic of `ids` (with its subtree) at `at`, keeping their document order.
    /// All-or-nothing is the caller's job (the editor rolls the map back on error).
    pub fn move_many(&mut self, ids: &[TopicId], at: DropAt) -> Result<(), CoreError> {
        let tops = self.top_level(ids);
        if tops.is_empty() {
            return Err(CoreError::Validation("nothing to move".to_owned()));
        }
        let mut last = None;
        for id in tops {
            match at {
                DropAt::Into(parent) => self.move_to(id, parent, usize::MAX)?,
                DropAt::Before(anchor) => self.move_beside(id, anchor, false)?,
                DropAt::After(anchor) => {
                    // Each topic lands after the previous one, so the group keeps its order.
                    let a = last.unwrap_or(anchor);
                    self.move_beside(id, a, true)?;
                    last = Some(id);
                }
            }
        }
        if let DropAt::Into(parent) = at {
            self.topic_mut(parent)?.collapsed = false;
        }
        Ok(())
    }

    /// Depth-first `(id, depth)` list of topics a viewer shows: children of collapsed topics are hidden.
    #[must_use]
    pub fn visible(&self) -> Vec<(TopicId, usize)> {
        let mut out = Vec::with_capacity(self.topics.len());
        let mut stack = vec![(self.root, 0)];
        while let Some((id, depth)) = stack.pop() {
            let Some(t) = self.topics.get(&id) else {
                continue;
            };
            out.push((id, depth));
            if !t.collapsed {
                stack.extend(t.children.iter().rev().map(|&c| (c, depth + 1)));
            }
        }
        out
    }

    pub fn to_json(&self) -> Result<String, CoreError> {
        serde_json::to_string(self).map_err(|e| CoreError::Storage(e.to_string()))
    }

    /// Parses and checks untrusted JSON: ids, parent links and reachability must all agree.
    pub fn from_json(json: &str) -> Result<Self, CoreError> {
        let map: Self =
            serde_json::from_str(json).map_err(|e| CoreError::Storage(e.to_string()))?;
        map.validate()?;
        Ok(map)
    }

    fn validate(&self) -> Result<(), CoreError> {
        let bad = |m: &str| Err(CoreError::Validation(format!("invalid mind map: {m}")));
        if self.version > FORMAT_VERSION {
            return bad("saved by a newer version of the app");
        }
        if self.topics.len() > MAX_TOPICS {
            return bad("too many topics");
        }
        match self.topics.get(&self.root) {
            Some(r) if r.parent.is_none() => {}
            _ => return bad("missing root"),
        }
        let mut seen = 0;
        let mut stack = vec![self.root];
        while let Some(id) = stack.pop() {
            seen += 1;
            if seen > self.topics.len() {
                return bad("cycle");
            }
            let Some(t) = self.topics.get(&id) else {
                return bad("dangling child");
            };
            if t.id != id || id >= self.next_id {
                return bad("id mismatch");
            }
            // Same limits the editing methods enforce; a hand-edited file must not bypass them.
            if t.title.chars().count() > MAX_TITLE_LEN
                || t.note.chars().count() > MAX_NOTE_LEN
                || t.assignee.chars().count() > MAX_ASSIGNEE_LEN
                || t.tags.len() > MAX_TAGS
                || t.tags.iter().any(|g| g.chars().count() > MAX_TAG_LEN)
                || t.priority.is_some_and(|p| p > MAX_PRIORITY)
                || t.style > MAX_STYLE
                || matches!((t.start, t.end), (Some(s), Some(e)) if e < s)
            {
                return bad("a field is out of range");
            }
            for &c in &t.children {
                if self.topics.get(&c).and_then(|x| x.parent) != Some(id) {
                    return bad("parent link mismatch");
                }
                stack.push(c);
            }
        }
        if seen != self.topics.len() {
            return bad("unreachable topic");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_task_fields_validate_and_old_files_still_load() {
        let mut m = MindMap::new("r").unwrap_or_else(|_| unreachable!());
        m.set_tags(0, " #a, b ,a,,").ok();
        assert_eq!(
            m.get(0).map(|t| t.tags.clone()),
            Some(vec!["a".to_owned(), "b".to_owned()])
        );
        assert!(m.set_tags(0, &"x".repeat(25)).is_err());
        assert!(m.set_assignee(0, &"y".repeat(61)).is_err());
        m.set_status(0, Some(Status::Done)).ok();
        assert_eq!(m.completion_percent(), Some(100));
        let kid = m.add_child(0, "k").unwrap_or_default();
        m.set_status(kid, Some(Status::InProgress)).ok();
        assert_eq!(m.completion_percent(), Some(50));
        assert_eq!(m.child_progress(0), (0, 1));
        assert!(m.set_style(0, MAX_STYLE + 1).is_err());
        let old = r#"{"id":0,"title":"t","parent":null,"children":[],"collapsed":false}"#;
        assert!(serde_json::from_str::<Topic>(old).is_ok());
    }

    #[test]
    fn test_indent_moves_under_previous_sibling_and_outdent_reverses() {
        let mut m = MindMap::new("r").unwrap_or_else(|_| unreachable!());
        let a = m.add_child(0, "a").unwrap_or_default();
        let b = m.add_child(0, "b").unwrap_or_default();
        m.indent(b).ok();
        assert_eq!(m.get(b).and_then(|t| t.parent), Some(a));
        m.outdent(b).ok();
        assert_eq!(m.get(b).and_then(|t| t.parent), Some(0));
        assert_eq!(m.get(0).map(|t| t.children.clone()), Some(vec![a, b]));
    }

    #[test]
    fn test_indent_and_outdent_reject_impossible_moves() {
        let mut m = MindMap::new("r").unwrap_or_else(|_| unreachable!());
        let a = m.add_child(0, "a").unwrap_or_default();
        assert!(m.indent(a).is_err(), "first child has no previous sibling");
        assert!(m.outdent(a).is_err(), "top-level cannot go above the root");
        assert!(m.indent(0).is_err() && m.outdent(0).is_err());
    }

    use super::*;

    fn sample() -> (MindMap, TopicId, TopicId, TopicId) {
        let mut m = MindMap::new("Root").unwrap_or_else(|_| unreachable!());
        let a = m.add_child(0, "A").unwrap_or_default();
        let b = m.add_child(0, "B").unwrap_or_default();
        let a1 = m.add_child(a, "A1").unwrap_or_default();
        (m, a, b, a1)
    }

    #[test]
    fn test_sibling_goes_right_after_target() {
        let (mut m, a, b, _) = sample();
        let x = m.add_sibling(a, "X");
        assert_eq!(
            m.get(0).map(|t| t.children.clone()),
            x.map(|x| vec![a, x, b]).ok()
        );
    }

    #[test]
    fn test_remove_drops_subtree_and_keeps_root() {
        let (mut m, a, _, a1) = sample();
        assert!(m.remove(a).is_ok());
        assert!(m.get(a).is_none() && m.get(a1).is_none());
        assert!(matches!(m.remove(0), Err(CoreError::Validation(_))));
    }

    #[test]
    fn test_move_rejects_cycle_and_moves_subtree() {
        let (mut m, a, b, a1) = sample();
        assert!(matches!(m.move_to(a, a1, 0), Err(CoreError::Validation(_))));
        assert!(m.move_to(a, b, 0).is_ok());
        assert_eq!(m.get(a).and_then(|t| t.parent), Some(b));
        assert_eq!(m.visible().len(), 4);
    }

    #[test]
    fn test_collapsed_hides_children() {
        let (mut m, a, _, _) = sample();
        assert!(m.toggle_collapsed(a).is_ok());
        assert_eq!(m.visible().len(), 3);
    }

    #[test]
    fn test_json_round_trip_and_rejects_corruption() {
        let (m, _, _, _) = sample();
        let json = m.to_json().unwrap_or_default();
        assert_eq!(MindMap::from_json(&json), Ok(m));
        let broken = json.replace("\"parent\":0", "\"parent\":2");
        assert!(MindMap::from_json(&broken).is_err());
    }

    #[test]
    fn test_tag_counts_and_topics_tagged() {
        let mut m = MindMap::new("Root").unwrap_or_else(|_| unreachable!());
        let a = m.add_child(0, "A").unwrap_or_default();
        let b = m.add_child(0, "B").unwrap_or_default();
        assert!(m.set_tags(a, "x, y").is_ok() && m.set_tags(b, "x").is_ok());
        assert_eq!(
            m.tag_counts(),
            vec![("x".to_owned(), 2), ("y".to_owned(), 1)]
        );
        assert_eq!(m.topics_tagged("x"), vec![a, b]);
        assert_eq!(m.topics_tagged("nope"), Vec::<TopicId>::new());
    }

    #[test]
    fn test_scheduling_orders_by_document_and_rejects_backwards_ranges() {
        let mut m = MindMap::new("r").unwrap_or_else(|_| unreachable!());
        let a = m.add_child(0, "a").unwrap_or_default();
        let b = m.add_child(0, "b").unwrap_or_default();
        assert!(m.set_dates(b, Some(10), Some(12)).is_ok());
        assert!(m.set_dates(a, Some(5), None).is_ok());
        assert!(m.set_dates(a, Some(9), Some(8)).is_err());
        assert_eq!(m.scheduled(), vec![(a, 5, 5), (b, 10, 12)]);
        assert!(m.set_dates(b, None, None).is_ok());
        assert_eq!(m.scheduled(), vec![(a, 5, 5)]);
    }

    #[test]
    fn test_from_json_rejects_out_of_range_fields_and_newer_versions() {
        let json = MindMap::new("r")
            .and_then(|m| m.to_json())
            .unwrap_or_default();
        assert!(MindMap::from_json(&json).is_ok());
        let long = json.replace("\"r\"", &format!("\"{}\"", "x".repeat(MAX_TITLE_LEN + 1)));
        assert!(MindMap::from_json(&long).is_err());
        let newer = json.replace("\"version\":1", "\"version\":2");
        assert!(MindMap::from_json(&newer).is_err());
        // Files saved before versioning have no field and still load.
        let old = json.replace("\"version\":1,", "");
        assert!(MindMap::from_json(&old).is_ok());
    }
}
