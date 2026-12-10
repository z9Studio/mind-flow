//! Interactive mind map canvas: renders the laid-out tree and handles keyboard/mouse editing.

use std::collections::HashMap;

use app_core::{Dir, Editor, MindMap, NodeBox, TopicId, layout};
use gpui::{
    AnyElement, AppContext as _, ClickEvent, Context, Entity, FocusHandle, Focusable as _, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use rust_i18n::t;

use crate::text_input::{TextInput, TextInputEvent};
use crate::theme::{ThemeColors, theme};

const LINE: f32 = 1.5;

/// Where keyboard focus should move on the next render (needs a `Window`, which events lack).
enum Focus {
    Keep,
    Map,
    Rename,
}

pub struct MindMapView {
    editor: Editor,
    focus_handle: FocusHandle,
    rename: Entity<TextInput>,
    renaming: bool,
    want_focus: Focus,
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
        match (key, m.platform || m.control) {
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

    /// One topic box; the selected topic shows the rename input while renaming.
    fn node_element(
        &self,
        n: NodeBox,
        colors: ThemeColors,
        cx: &mut Context<'_, Self>,
    ) -> Option<AnyElement> {
        let topic = self.editor.map().get(n.id)?;
        let id = n.id;
        let editing = id == self.editor.selected() && self.renaming;
        let highlighted = id == self.editor.selected() && !self.renaming;
        let body = if editing {
            self.rename.clone().into_any_element()
        } else if topic.collapsed && !topic.children.is_empty() {
            format!("{} (+{})", topic.title, topic.children.len()).into_any_element()
        } else {
            topic.title.clone().into_any_element()
        };
        let (fill, text) = if highlighted {
            (colors.accent, colors.accent_foreground)
        } else {
            (colors.surface, colors.foreground)
        };
        Some(
            div()
                .id(("topic", id))
                .absolute()
                .left(px(n.x))
                .top(px(n.y))
                .w(px(n.w))
                .h(px(n.h))
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .rounded_lg()
                .border_1()
                .border_color(if id == self.editor.selected() {
                    colors.accent
                } else {
                    colors.border
                })
                .bg(fill)
                .text_sm()
                .text_color(text)
                .cursor_pointer()
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    this.on_node_click(id, event, cx);
                }))
                .child(body)
                .into_any_element(),
        )
    }

    fn on_node_click(&mut self, id: TopicId, event: &ClickEvent, cx: &mut Context<'_, Self>) {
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

fn line(x: f32, y: f32, w: f32, h: f32, color: Hsla) -> AnyElement {
    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w))
        .h(px(h))
        .bg(color)
        .into_any_element()
}

/// Elbow connector from the parent's right edge to the child's left edge.
// shortcut: built from three thin divs; swap for one painted path on the canvas renderer.
fn connector(a: NodeBox, b: NodeBox, color: Hsla) -> [AnyElement; 3] {
    let (x1, y1) = (a.x + a.w, a.y + a.h / 2.0);
    let (x2, y2) = (b.x, b.y + b.h / 2.0);
    let mid = x1 + (x2 - x1) / 2.0;
    [
        line(x1, y1, mid - x1, LINE, color),
        line(mid, y1.min(y2), LINE, (y2 - y1).abs() + LINE, color),
        line(mid, y2, x2 - mid, LINE, color),
    ]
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
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(t!("map.hint").into_owned()),
            )
    }
}
