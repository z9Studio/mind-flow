//! Editing session over a [`MindMap`]: selection, structural edits, navigation, undo/redo.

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

    /// Selects `id` if it exists; unknown ids are ignored.
    pub fn select(&mut self, id: TopicId) {
        if self.map.get(id).is_some() {
            self.selected = id;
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

    /// Deletes the selection and its subtree, then selects its parent.
    pub fn delete_selected(&mut self) -> Result<(), CoreError> {
        let sel = self.selected;
        let parent = self.map.get(sel).and_then(|t| t.parent);
        self.edit(|m| m.remove(sel))?;
        self.selected = parent.unwrap_or_else(|| self.map.root());
        Ok(())
    }

    pub fn rename_selected(&mut self, title: &str) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.rename(sel, title))
    }

    /// Drag-and-drop: re-parents the selected topic as the last child of `parent`.
    pub fn move_selected_under(&mut self, parent: TopicId) -> Result<(), CoreError> {
        let sel = self.selected;
        self.edit(|m| m.move_to(sel, parent, usize::MAX))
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
        if self.map.get(self.selected).is_none() {
            self.selected = self.map.root();
        }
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
}
