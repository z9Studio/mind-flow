//! Mind map editor view: owns the editing session, camera and selection; rendering lives in
//! `mindmap_paint` / `mindmap_controls` / `inspector` / `outline`.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use app_core::{Dir, Editor, Layout, MindMap, NodeBox, TopicId, Viewport, layout};
use gpui::prelude::*;
use gpui::{
    Bounds, ClickEvent, Context, Entity, FocusHandle, Focusable as _, KeyDownEvent, Pixels,
    Subscription, Window, div,
};
use rust_i18n::t;

use crate::inspector::Inspector;
use crate::text_input::{TextInput, TextInputEvent};

gpui::actions!(mindflow, [AddChildTopic]);

/// Key context of the canvas; bindings scoped to it outrank the component library's Tab handling.
const KEY_CONTEXT: &str = "MindMap";

/// Registers the canvas key bindings. Call once after `gpui::init`.
pub fn init_keys(cx: &mut gpui::App) {
    cx.bind_keys([gpui::KeyBinding::new(
        "tab",
        AddChildTopic,
        Some(KEY_CONTEXT),
    )]);
}

/// Notifications for the owner of the editor.
#[derive(Debug, Clone)]
pub enum MapEvent {
    /// A file was opened or saved; feeds the Home dashboard's recent list.
    Touched { path: PathBuf, topics: usize },
}

impl gpui::EventEmitter<MapEvent> for MindMapView {}

/// Where keyboard focus should move on the next render (needs a `Window`, which events lack).
pub(crate) enum Focus {
    Keep,
    Map,
    Rename,
}

/// Which panes of the editor are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Canvas,
    Outline,
    Split,
    Timeline,
    Present,
}

/// Mouse-drag panning: where the drag began and the pan at that moment.
#[derive(Clone, Copy)]
pub(crate) struct Drag {
    pub(crate) from: (f32, f32),
    pub(crate) pan: (f32, f32),
}

/// A topic being dragged with the mouse (canvas-local pixels).
#[derive(Clone, Copy)]
pub(crate) struct NodeDrag {
    pub(crate) from: (f32, f32),
    pub(crate) cur: (f32, f32),
    /// Past the click threshold, so a release is a drop rather than a click.
    pub(crate) moved: bool,
}

/// Layout cached per editor revision, with an id index.
pub(crate) struct Cached {
    revision: u64,
    pub(crate) lay: Rc<Layout>,
    pub(crate) index: HashMap<TopicId, usize>,
}

// Independent UI-state flags (renaming, fit_pending, suppress_click, ...), not a state machine.
#[allow(clippy::struct_excessive_bools)]
pub struct MindMapView {
    pub(crate) editor: Editor,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) rename: Entity<TextInput>,
    pub(crate) renaming: bool,
    pub(crate) want_focus: Focus,
    /// Native file the map is saved to; `None` for a new map or one imported from `.xmind`.
    pub(crate) path: Option<PathBuf>,
    /// Editor revision last written to disk; `None` means the content was never saved.
    pub(crate) saved: Option<u64>,
    pub(crate) status: Option<String>,
    pub(crate) confirm_discard: bool,
    pub(crate) vp: Viewport,
    pub(crate) fit_pending: bool,
    pub(crate) canvas_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(crate) drag: Option<Drag>,
    /// Hand tool: dragging anywhere, topics included, pans the canvas instead of editing.
    pub(crate) hand: bool,
    /// A timeline bar being dragged to new dates.
    pub(crate) tl_drag: Option<crate::mindmap_timeline::BarDrag>,
    /// A press on the minimap is steering the camera.
    pub(crate) minimap_drag: bool,
    pub(crate) node_drag: Option<NodeDrag>,
    pub(crate) drop: Option<app_core::DropAt>,
    pub(crate) marquee: Option<crate::mindmap_dnd::Marquee>,
    /// The press that began the current click already edited the selection (shift/cmd-click).
    pub(crate) toggled: bool,
    /// Set when a drag ended so the click that follows the mouse-up is ignored.
    pub(crate) suppress_click: bool,
    pub(crate) mode: ViewMode,
    pub(crate) cache: Option<Cached>,
    pub(crate) inspector: Inspector,
    pub(crate) slide: usize,
    pub(crate) present_set: std::collections::HashSet<TopicId>,
    _rename_sub: Subscription,
}

impl MindMapView {
    pub fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let map = MindMap::new(&t!("map.central"))
            .or_else(|_| MindMap::new("Central Topic"))
            .expect("literal title is valid");
        let rename = cx.new(|cx| TextInput::new("", cx));
        let rename_sub = cx.subscribe(&rename, |this, input, event, cx| {
            if matches!(event, TextInputEvent::Submit) {
                let title = input.read(cx).value().to_owned();
                this.finish_rename(Some(&title), cx);
            }
        });
        Self {
            editor: Editor::new(map),
            focus_handle: cx.focus_handle(),
            rename,
            renaming: false,
            want_focus: Focus::Map,
            path: None,
            saved: Some(0),
            status: None,
            confirm_discard: false,
            vp: Viewport::default(),
            fit_pending: true,
            canvas_bounds: Rc::new(Cell::new(Bounds::default())),
            drag: None,
            hand: false,
            tl_drag: None,
            minimap_drag: false,
            node_drag: None,
            drop: None,
            marquee: None,
            toggled: false,
            suppress_click: false,
            mode: ViewMode::Canvas,
            cache: None,
            inspector: Inspector::new(window, cx),
            slide: 0,
            present_set: std::collections::HashSet::new(),
            _rename_sub: rename_sub,
        }
    }

    pub fn set_mode(&mut self, mode: ViewMode, cx: &mut Context<'_, Self>) {
        self.mode = mode;
        cx.notify();
    }

    #[must_use]
    pub fn mode(&self) -> ViewMode {
        self.mode
    }

    /// Layout of the current content, recomputed only when the editor revision changed.
    pub(crate) fn layout(&mut self) -> Rc<Layout> {
        let rev = self.editor.revision();
        if self.cache.as_ref().is_none_or(|c| c.revision != rev) {
            let lay = layout(self.editor.map());
            let index = lay
                .nodes
                .iter()
                .enumerate()
                .map(|(i, n)| (n.id, i))
                .collect();
            self.cache = Some(Cached {
                revision: rev,
                lay: Rc::new(lay),
                index,
            });
        }
        self.cache
            .as_ref()
            .map_or_else(Default::default, |c| c.lay.clone())
    }

    pub(crate) fn node_box(&mut self, id: TopicId) -> Option<NodeBox> {
        let lay = self.layout();
        let i = *self.cache.as_ref()?.index.get(&id)?;
        lay.nodes.get(i).copied()
    }

    #[must_use]
    pub(crate) fn topic_count(&self) -> usize {
        self.editor.map().len()
    }

    /// The last file operation's message ("Saved", "Opened", ...), if any.
    #[must_use]
    pub(crate) fn status_text(&self) -> Option<String> {
        self.status.clone()
    }

    /// Selects every shown topic carrying `tag` and brings the first into view.
    pub(crate) fn select_tag(&mut self, tag: &str, cx: &mut Context<'_, Self>) {
        let ids = self.editor.map().topics_tagged(tag);
        self.editor.select_many(&ids);
        if let Some(&first) = ids.first() {
            self.reveal(first, cx);
        }
        cx.notify();
    }

    pub(crate) fn begin_rename(&mut self, cx: &mut Context<'_, Self>) {
        self.start_rename(true, cx);
    }

    /// `prefill` loads the current title; a fresh topic starts empty so typing replaces its
    /// default name (a blank commit keeps it, because the model ignores blank titles).
    fn start_rename(&mut self, prefill: bool, cx: &mut Context<'_, Self>) {
        let title = self
            .editor
            .map()
            .get(self.editor.selected())
            .filter(|_| prefill)
            .map(|t| t.title.clone());
        self.rename.update(cx, |input, cx| {
            input.set_value(title.unwrap_or_default(), cx);
        });
        self.renaming = true;
        self.want_focus = Focus::Rename;
        cx.notify();
    }

    /// Ends rename mode; `Some(title)` commits it (blank titles are ignored by the model).
    pub(crate) fn finish_rename(&mut self, title: Option<&str>, cx: &mut Context<'_, Self>) {
        if let Some(title) = title {
            Self::report(self.editor.rename_selected(title));
        }
        self.renaming = false;
        self.want_focus = Focus::Map;
        cx.notify();
    }

    /// A rejected edit (e.g. deleting the central topic) just does nothing; log for diagnosis.
    pub(crate) fn report(result: Result<(), app_core::CoreError>) {
        if let Err(err) = result {
            tracing::debug!(%err, "mind map edit rejected");
        }
    }

    /// Adds a topic, then lets the user type its title straight away.
    pub(crate) fn add_and_rename(&mut self, child: bool, cx: &mut Context<'_, Self>) {
        let title = t!("map.new_topic").into_owned();
        let added = if child {
            self.editor.add_child(&title)
        } else {
            self.editor.add_sibling(&title)
        };
        match added {
            Ok(id) => {
                self.start_rename(false, cx);
                self.reveal(id, cx);
            }
            Err(err) => tracing::debug!(%err, "mind map edit rejected"),
        }
    }

    pub(crate) fn on_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        if self.renaming {
            if key == "escape" {
                self.finish_rename(None, cx);
            }
            return;
        }
        if self.mode == ViewMode::Present {
            match key {
                "right" | "space" | "down" | "enter" => self.go_slide(self.slide + 1, window, cx),
                "left" | "up" => self.go_slide(self.slide.saturating_sub(1), window, cx),
                "escape" => self.mode = ViewMode::Canvas,
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let cmd = m.platform || m.control;
        if !(cmd && key == "o") {
            self.confirm_discard = false;
        }
        match (key, cmd) {
            ("s", true) => self.save(m.shift, false, cx),
            ("e", true) => self.save(true, true, cx),
            ("o", true) => self.open(cx),
            ("0", true) => self.fit(cx),
            ("=" | "+", true) => self.zoom_by(1.2, window, cx),
            ("-", true) => self.zoom_by(1.0 / 1.2, window, cx),
            ("]", true) => Self::report(self.editor.indent_selected()),
            ("[", true) => Self::report(self.editor.outdent_selected()),
            ("tab", false) => self.add_and_rename(true, cx),
            ("enter", false) => self.add_and_rename(false, cx),
            ("f2", false) => self.begin_rename(cx),
            ("h", false) if !m.shift && !m.alt => self.hand = !self.hand,
            ("a", true) => self.editor.select_all(),
            ("escape", false) => {
                self.cancel_drag();
                self.editor.select(self.editor.selected());
            }
            ("delete" | "backspace", false) => Self::report(self.editor.delete_selected()),
            ("space", false) => Self::report(self.editor.toggle_collapse()),
            ("up", false) => self.editor.navigate(Dir::Up),
            ("down", false) => self.editor.navigate(Dir::Down),
            ("left", false) => self.editor.navigate(Dir::Left),
            ("right", false) => self.editor.navigate(Dir::Right),
            ("z", true) if m.shift => {
                let _ = self.editor.redo();
            }
            ("z", true) => {
                let _ = self.editor.undo();
            }
            ("y", true) => {
                let _ = self.editor.redo();
            }
            _ => return,
        }
        // Handled: stop GPUI from also using Tab/Enter/arrows for focus traversal.
        cx.stop_propagation();
        let sel = self.editor.selected();
        self.reveal(sel, cx);
        cx.notify();
    }

    pub(crate) fn on_node_click(
        &mut self,
        id: TopicId,
        event: &ClickEvent,
        cx: &mut Context<'_, Self>,
    ) {
        // GPUI delivers the node's click before the canvas sees the mouse-up, so a finished drag
        // is recognised by the drag still being in flight.
        let dragged = self.node_drag.is_some_and(|d| d.moved);
        if self.hand
            || std::mem::take(&mut self.suppress_click)
            || std::mem::take(&mut self.toggled)
            || dragged
        {
            return;
        }
        if self.renaming {
            let title = self.rename.read(cx).value().to_owned();
            self.finish_rename(Some(&title), cx);
        }
        self.editor.select(id);
        if event.click_count() >= 2 {
            self.begin_rename(cx);
        }
        self.want_focus = if self.renaming {
            Focus::Rename
        } else {
            Focus::Map
        };
        cx.notify();
    }
}

impl Render for MindMapView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        match std::mem::replace(&mut self.want_focus, Focus::Keep) {
            Focus::Map => self.focus_handle.focus(window, cx),
            Focus::Rename => self.rename.focus_handle(cx).focus(window, cx),
            Focus::Keep => {}
        }
        let present = self.mode == ViewMode::Present;
        let show_outline = matches!(self.mode, ViewMode::Outline | ViewMode::Split);
        let show_timeline = self.mode == ViewMode::Timeline;
        let show_canvas = !matches!(self.mode, ViewMode::Outline | ViewMode::Timeline);
        div()
            .id("mindmap")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &AddChildTopic, window, cx| {
                // Only when the canvas itself has focus; inputs inside keep Tab for focus moves.
                if this.renaming || !this.focus_handle.is_focused(window) {
                    cx.propagate();
                    return;
                }
                this.add_and_rename(true, cx);
                let sel = this.editor.selected();
                this.reveal(sel, cx);
                cx.notify();
            }))
            .size_full()
            .flex()
            .on_key_down(
                cx.listener(|this, e: &KeyDownEvent, window, cx| this.on_key(e, window, cx)),
            )
            .when(show_outline, |el| el.child(self.outline(!show_canvas, cx)))
            .when(show_timeline, |el| el.child(self.timeline(cx)))
            .when(show_canvas, |el| el.child(self.canvas_area(window, cx)))
            .child(if present {
                self.notes_panel().into_any_element()
            } else {
                self.inspector_panel(window, cx).into_any_element()
            })
    }
}
