//! Interactive mind map canvas: renders the laid-out tree and handles keyboard/mouse editing.

use std::collections::HashMap;
use std::path::PathBuf;

use app_core::{Dir, Editor, MindMap, NodeBox, TopicId, layout};
use gpui::{
    AnyElement, AppContext as _, ClickEvent, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use rust_i18n::t;

use crate::mindmap_paint::connector;
use crate::text_input::{TextInput, TextInputEvent};
use crate::theme::theme;

/// Where keyboard focus should move on the next render (needs a `Window`, which events lack).
pub(crate) enum Focus {
    Keep,
    Map,
    Rename,
}

pub struct MindMapView {
    pub(crate) editor: Editor,
    focus_handle: FocusHandle,
    pub(crate) rename: Entity<TextInput>,
    pub(crate) renaming: bool,
    pub(crate) want_focus: Focus,
    /// Native file the map is saved to; `None` for a new map or one imported from `.xmind`.
    pub(crate) path: Option<PathBuf>,
    /// Editor revision last written to disk; `None` means the content was never saved.
    pub(crate) saved: Option<u64>,
    pub(crate) status: Option<String>,
    pub(crate) confirm_discard: bool,
    _rename_sub: Subscription,
}

impl MindMapView {
    pub fn new(cx: &mut Context<'_, Self>) -> Self {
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
            _rename_sub: rename_sub,
        }
    }

    fn begin_rename(&mut self, cx: &mut Context<'_, Self>) {
        let title = self
            .editor
            .map()
            .get(self.editor.selected())
            .map(|t| t.title.clone());
        self.rename.update(cx, |input, cx| {
            input.set_value(title.unwrap_or_default(), cx);
        });
        self.renaming = true;
        self.want_focus = Focus::Rename;
        cx.notify();
    }

    /// Ends rename mode; `Some(title)` commits it (blank titles are ignored by the model).
    fn finish_rename(&mut self, title: Option<&str>, cx: &mut Context<'_, Self>) {
        if let Some(title) = title {
            Self::report(self.editor.rename_selected(title).map(drop));
        }
        self.renaming = false;
        self.want_focus = Focus::Map;
        cx.notify();
    }

    /// A rejected edit (e.g. deleting the central topic) just does nothing; log for diagnosis.
    fn report(result: Result<(), app_core::CoreError>) {
        if let Err(err) = result {
            tracing::debug!(%err, "mind map edit rejected");
        }
    }

    /// Adds a topic, then lets the user type its title straight away.
    fn add_and_rename(&mut self, child: bool, cx: &mut Context<'_, Self>) {
        let title = t!("map.new_topic").into_owned();
        let added = if child {
            self.editor.add_child(&title)
        } else {
            self.editor.add_sibling(&title)
        };
        match added {
            Ok(_) => self.begin_rename(cx),
            Err(err) => tracing::debug!(%err, "mind map edit rejected"),
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<'_, Self>) {
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        if self.renaming {
            if key == "escape" {
                self.finish_rename(None, cx);
            }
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
            ("tab", false) => self.add_and_rename(true, cx),
            ("enter", false) => self.add_and_rename(false, cx),
            ("f2", false) => self.begin_rename(cx),
            ("delete" | "backspace", false) => Self::report(self.editor.delete_selected()),
            ("space", false) => Self::report(self.editor.toggle_collapse()),
            ("up", false) => self.editor.navigate(Dir::Up),
            ("down", false) => self.editor.navigate(Dir::Down),
            ("left", false) => self.editor.navigate(Dir::Left),
            ("right", false) => self.editor.navigate(Dir::Right),
            ("z", true) if m.shift => drop(self.editor.redo()),
            ("z", true) => drop(self.editor.undo()),
            ("y", true) => drop(self.editor.redo()),
            _ => return,
        }
        cx.notify();
    }

    pub(crate) fn on_node_click(
        &mut self,
        id: TopicId,
        event: &ClickEvent,
        cx: &mut Context<'_, Self>,
    ) {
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
            Focus::Map => self.focus_handle.focus(window),
            Focus::Rename => self.rename.focus_handle(cx).focus(window),
            Focus::Keep => {}
        }
        let colors = theme(cx);
        let lay = layout(self.editor.map());
        let boxes: HashMap<TopicId, NodeBox> = lay.nodes.iter().map(|n| (n.id, *n)).collect();

        let mut items: Vec<AnyElement> = Vec::with_capacity(lay.nodes.len() + lay.edges.len() * 3);
        for (p, c) in &lay.edges {
            if let (Some(&a), Some(&b)) = (boxes.get(p), boxes.get(c)) {
                items.extend(connector(a, b, colors.border));
            }
        }
        items.extend(
            lay.nodes
                .iter()
                .filter_map(|n| self.node_element(*n, colors, cx)),
        );

        div()
            .id("mindmap")
            .track_focus(&self.focus_handle)
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| this.on_key(event, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, _| {
                    if !this.renaming {
                        this.focus_handle.focus(window);
                    }
                }),
            )
            .child(
                div()
                    .id("map-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_scroll()
                    .rounded_md()
                    .border_1()
                    .border_color(colors.border)
                    .bg(colors.background)
                    .child(
                        div()
                            .relative()
                            .w(px(lay.width))
                            .h(px(lay.height))
                            .children(items),
                    ),
            )
            .child(self.footer(colors))
    }
}
