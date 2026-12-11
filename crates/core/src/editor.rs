//! Editing session over a [`MindMap`]: selection, structural edits, navigation, undo/redo.

use crate::mindmap::DropAt;
use crate::{CoreError, MindMap, TopicId};

/// shortcut: history keeps whole-map snapshots (fine for thousands of topics); move to
/// per-operation deltas when maps get large.
const HISTORY_LIMIT: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone)]
pub struct Editor {
    map: MindMap,
    selected: TopicId,
    /// Further selected topics besides `selected` (the primary one the inspector shows).
    also: Vec<TopicId>,
    undo: Vec<MindMap>,
    redo: Vec<MindMap>,
    revision: u64,
}

impl Editor {
    #[must_use]
    pub fn new(map: MindMap) -> Self {
        let selected = map.root();
        Self {
            map,
            selected,
            also: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
        }
    }

    #[must_use]
    pub fn map(&self) -> &MindMap {
        &self.map
    }

    #[must_use]
    pub fn selected(&self) -> TopicId {
        self.selected
    }

    /// Bumps on every edit, undo and redo; equal revisions mean identical content.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Selects only `id` if it exists; unknown ids are ignored.
    pub fn select(&mut self, id: TopicId) {
        if self.map.get(id).is_some() {
            self.selected = id;
            self.also.clear();
        }
    }

    /// Every selected topic, primary first.
    #[must_use]
    pub fn selection(&self) -> Vec<TopicId> {
        std::iter::once(self.selected)
            .chain(self.also.iter().copied())
            .collect()
    }

    #[must_use]
    pub fn is_selected(&self, id: TopicId) -> bool {
        id == self.selected || self.also.contains(&id)
    }

    /// Adds `id` to the selection (it becomes the primary one) or, if already selected, removes
    /// it; the last remaining topic cannot be deselected.
    pub fn toggle_select(&mut self, id: TopicId) {
        if self.map.get(id).is_none() {
            return;
        }
        if self.is_selected(id) {
            let mut rest = self.selection();
            rest.retain(|&t| t != id);
            if let Some(&first) = rest.first() {
                self.selected = first;
                self.also = rest[1..].to_vec();
            }
        } else {
            // The central topic is only the default selection: it never joins a group.
            if self.selected != self.map.root() {
                self.also.push(self.selected);
            }
            self.selected = id;
        }
    }

    /// Selects exactly the topics of `ids` that exist; the last one becomes the primary.
    pub fn select_many(&mut self, ids: &[TopicId]) {
        let mut ids: Vec<TopicId> = ids
            .iter()
            .copied()
            .filter(|&i| self.map.get(i).is_some())
            .collect();
        if let Some(primary) = ids.pop() {
            self.selected = primary;
            self.also = ids;
        }
    }

    /// Puts back a selection read earlier with [`Editor::selection`] (primary first).
    pub fn restore_selection(&mut self, sel: &[TopicId]) {
        if let Some((&primary, rest)) = sel.split_first() {
            self.select(primary);
            self.also = rest
                .iter()
                .copied()
                .filter(|&i| self.map.get(i).is_some())
                .collect();
        }
    }

    pub fn select_all(&mut self) {
        let all: Vec<TopicId> = self.map.visible().into_iter().map(|(id, _)| id).collect();
        self.select_many(&all);
    }

    /// Drops selected ids that no longer exist (after an edit, undo or redo).
    fn prune_selection(&mut self) {
        let map = &self.map;
        self.also.retain(|&i| map.get(i).is_some());
        if map.get(self.selected).is_none() {
            self.selected = map.root();
            self.also.clear();
        }
    }

    /// Runs one edit; on success it becomes one undo step, on failure the map is untouched.
    fn edit<T>(
        &mut self,
        f: impl FnOnce(&mut MindMap) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        let before = self.map.clone();
        match f(&mut self.map) {
            Ok(v) => {
                if self.undo.len() == HISTORY_LIMIT {
                    self.undo.remove(0);
                }
                self.undo.push(before);
                self.redo.clear();
                self.revision += 1;
                self.prune_selection();
                Ok(v)
            }
            Err(e) => {
                self.map = before;
                Err(e)
            }
        }
    }

    /// Adds a child under the selection (expanding it) and selects the new topic.
    pub fn add_child(&mut self, title: &str) -> Result<TopicId, CoreError> {
        let parent = self.selected;
        let id = self.edit(|m| {
            if m.get(parent).is_some_and(|t| t.collapsed) {
                m.toggle_collapsed(parent)?;
            }
            m.add_child(parent, title)
        })?;
        self.selected = id;
        Ok(id)
    }

    /// Adds a sibling after the selection; the central topic has none, so it gets a child.
    pub fn add_sibling(&mut self, title: &str) -> Result<TopicId, CoreError> {
        let sel = self.selected;
        if sel == self.map.root() {
            return self.add_child(title);
        }
        let id = self.edit(|m| m.add_sibling(sel, title))?;
        self.selected = id;
        Ok(id)
    }

    /// Deletes every selected topic with its subtree, then selects the first one's parent.
    pub fn delete_selected(&mut self) -> Result<(), CoreError> {
        let ids = self.map.top_level(&self.selection());
        let parent = ids
            .first()
            .and_then(|&i| self.map.get(i))
            .and_then(|t| t.parent);
        if ids.is_empty() {
            return Err(CoreError::Validation(
                "the central topic cannot be removed".to_owned(),
            ));
        }
        self.edit(|m| ids.iter().try_for_each(|&id| m.remove(id)))?;
        self.select(parent.unwrap_or_else(|| self.map.root()));
        Ok(())
    }

    pub fn rename_selected(&mut self, title: &str) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.rename(sel, title))
    }

    /// Drag-and-drop: moves the whole selection (with subtrees) to `at`.
    pub fn drop_selection(&mut self, at: DropAt) -> Result<(), CoreError> {
        let ids = self.selection();
        self.edit(|m| m.move_many(&ids, at))
    }

    pub fn indent_selected(&mut self) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.indent(sel))
    }

    pub fn outdent_selected(&mut self) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.outdent(sel))
    }

    pub fn set_color(&mut self, color: Option<u8>) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.set_color(sel, color))
    }

    pub fn set_priority(&mut self, priority: Option<u8>) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.set_priority(sel, priority))
    }

    pub fn set_status(&mut self, status: Option<crate::Status>) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.set_status(sel, status))
    }

    pub fn toggle_boundary(&mut self) -> Result<(), CoreError> {
        let sel = self.selected;
        let on = self.map().get(sel).is_some_and(|t| t.boundary);
        self.edit(|m| m.set_boundary(sel, !on))
    }

    pub fn set_style(&mut self, style: u8) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.set_style(sel, style))
    }

    pub fn set_assignee(&mut self, assignee: &str) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.set_assignee(sel, assignee))
    }

    pub fn set_dates(&mut self, start: Option<i32>, end: Option<i32>) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.set_dates(sel, start, end))
    }

    pub fn set_tags(&mut self, tags: &str) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.set_tags(sel, tags))
    }

    pub fn set_note(&mut self, note: &str) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.set_note(sel, note))
    }

    /// Collapses/expands the selection; does nothing for a leaf.
    pub fn toggle_collapse(&mut self) -> Result<(), CoreError> {
        let sel = self.selected;
        if self.map.get(sel).is_some_and(|t| t.children.is_empty()) {
            return Ok(());
        }
        self.edit(|m| m.toggle_collapsed(sel))
    }

    /// Moves the selection: up/down among siblings, left to the parent, right to the first child.
    pub fn navigate(&mut self, dir: Dir) {
        let Some(t) = self.map.get(self.selected) else {
            return;
        };
        let siblings = |t: &crate::Topic| {
            t.parent
                .and_then(|p| self.map.get(p))
                .map(|p| p.children.clone())
        };
        let next = match dir {
            Dir::Left => t.parent,
            Dir::Right if !t.collapsed => t.children.first().copied(),
            Dir::Right => None,
            Dir::Up | Dir::Down => siblings(t).and_then(|s| {
                let at = s.iter().position(|&c| c == t.id)?;
                if dir == Dir::Up {
                    at.checked_sub(1)
                } else {
                    Some(at + 1)
                }
                .and_then(|i| s.get(i).copied())
            }),
        };
        if let Some(id) = next {
            self.selected = id;
        }
    }

    pub fn undo(&mut self) -> bool {
        self.swap_history(true)
    }

    pub fn redo(&mut self) -> bool {
        self.swap_history(false)
    }

    fn swap_history(&mut self, undo: bool) -> bool {
        let (from, to) = if undo {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(prev) = from.pop() else { return false };
        to.push(std::mem::replace(&mut self.map, prev));
        self.revision += 1;
        self.prune_selection();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        Editor::new(MindMap::new("Root").unwrap_or_else(|_| unreachable!()))
    }

    #[test]
    fn test_add_child_selects_it_and_undo_redo_round_trips() {
        let mut e = editor();
        let a = e.add_child("A").unwrap_or_default();
        assert_eq!((e.selected(), e.map().len()), (a, 2));
        assert!(e.undo() && e.map().len() == 1 && e.selected() == 0);
        assert!(e.redo() && e.map().len() == 2);
        assert!(!e.redo());
    }

    #[test]
    fn test_failed_edit_leaves_map_and_history_unchanged() {
        let mut e = editor();
        assert!(e.delete_selected().is_err());
        assert!(e.add_child("   ").is_err());
        assert!(!e.undo());
    }

    #[test]
    fn test_enter_on_root_adds_child_and_on_child_adds_sibling() {
        let mut e = editor();
        let a = e.add_sibling("A").unwrap_or_default();
        let b = e.add_sibling("B").unwrap_or_default();
        assert_eq!(e.map().get(0).map(|t| t.children.clone()), Some(vec![a, b]));
        assert_eq!(e.map().get(b).and_then(|t| t.parent), Some(0));
    }

    #[test]
    fn test_delete_selects_parent_and_navigation_walks_tree() {
        let mut e = editor();
        let a = e.add_child("A").unwrap_or_default();
        let a1 = e.add_child("A1").unwrap_or_default();
        e.navigate(Dir::Left);
        assert_eq!(e.selected(), a);
        e.navigate(Dir::Right);
        assert_eq!(e.selected(), a1);
        assert!(e.delete_selected().is_ok());
        assert_eq!(e.selected(), a);
    }

    #[test]
    fn test_adding_under_collapsed_topic_expands_it() {
        let mut e = editor();
        e.add_child("A").ok();
        e.add_child("A1").ok();
        e.navigate(Dir::Left);
        assert!(e.toggle_collapse().is_ok());
        assert!(e.add_child("A2").is_ok());
        assert_eq!(e.map().visible().len(), 4);
    }

    #[test]
    fn test_revision_changes_on_edit_undo_and_redo_but_not_on_failure() {
        let mut e = editor();
        assert!(e.delete_selected().is_err());
        assert_eq!(e.revision(), 0);
        e.add_child("A").ok();
        assert_eq!(e.revision(), 1);
        e.undo();
        assert_eq!(e.revision(), 2);
    }

    #[test]
    fn test_history_is_capped() {
        let mut e = editor();
        for _ in 0..HISTORY_LIMIT + 50 {
            e.add_child("n").ok();
        }
        let mut steps = 0;
        while e.undo() {
            steps += 1;
        }
        assert_eq!(steps, HISTORY_LIMIT);
    }

    #[test]
    fn test_multi_select_toggle_and_delete_all_selected() {
        let mut e = editor();
        let a = e.add_sibling("A").unwrap_or_default();
        let b = e.add_sibling("B").unwrap_or_default();
        let c = e.add_sibling("C").unwrap_or_default();
        e.select(a);
        e.toggle_select(c);
        assert_eq!((e.selected(), e.selection()), (c, vec![c, a]));
        e.toggle_select(c);
        assert_eq!(e.selection(), vec![a]);
        e.toggle_select(a);
        assert_eq!(e.selection(), vec![a], "last topic stays selected");
        e.select_many(&[a, c]);
        assert!(e.delete_selected().is_ok());
        assert_eq!(e.map().get(0).map(|t| t.children.clone()), Some(vec![b]));
        assert!(e.undo() && e.map().len() == 4);
    }

    #[test]
    #[allow(clippy::many_single_char_names)]
    fn test_drop_selection_into_before_after_keeps_order_and_rejects_cycles() {
        let mut e = editor();
        let ids: Vec<TopicId> = ["A", "B", "C", "D"]
            .iter()
            .map(|t| e.add_sibling(t).unwrap_or_default())
            .collect();
        let (a, b, c, d) = (ids[0], ids[1], ids[2], ids[3]);
        let kids = |e: &Editor, p| e.map().get(p).map(|t| t.children.clone());
        e.select_many(&[a, c]);
        assert!(e.drop_selection(DropAt::Into(b)).is_ok());
        assert_eq!(
            (kids(&e, 0), kids(&e, b)),
            (Some(vec![b, d]), Some(vec![a, c]))
        );
        assert!(e.drop_selection(DropAt::After(d)).is_ok());
        assert_eq!(kids(&e, 0), Some(vec![b, d, a, c]));
        assert!(e.drop_selection(DropAt::Before(b)).is_ok());
        assert_eq!(kids(&e, 0), Some(vec![a, c, b, d]));
        e.select(b);
        assert!(e.drop_selection(DropAt::Into(b)).is_err());
        e.select_many(&[d, 0]);
        assert!(
            e.drop_selection(DropAt::Into(d)).is_err(),
            "cannot drop into itself"
        );
        assert_eq!(kids(&e, 0), Some(vec![a, c, b, d]));
    }
}
