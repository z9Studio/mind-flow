//! Drawing pieces of the mind map view: connector lines, topic boxes and the footer.

use app_core::NodeBox;
use gpui::{
    AnyElement, ClickEvent, Context, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, px,
};
use rust_i18n::t;

use crate::mindmap_view::MindMapView;
use crate::theme::ThemeColors;

const LINE: f32 = 1.5;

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
pub(crate) fn connector(a: NodeBox, b: NodeBox, color: Hsla) -> [AnyElement; 3] {
    let (x1, y1) = (a.x + a.w, a.y + a.h / 2.0);
    let (x2, y2) = (b.x, b.y + b.h / 2.0);
    let mid = x1 + (x2 - x1) / 2.0;
    [
        line(x1, y1, mid - x1, LINE, color),
        line(mid, y1.min(y2), LINE, (y2 - y1).abs() + LINE, color),
        line(mid, y2, x2 - mid, LINE, color),
    ]
}

impl MindMapView {
    /// Hint on the left; file name, unsaved marker and the latest message on the right.
    pub(crate) fn footer(&self, colors: ThemeColors) -> impl IntoElement {
        let name = self.path.as_ref().and_then(|p| p.file_name()).map_or_else(
            || t!("map.untitled").into_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        let marker = if self.is_dirty() { " •" } else { "" };
        let status = self.status.clone().unwrap_or_default();
        div()
            .flex()
            .justify_between()
            .gap_4()
            .text_xs()
            .text_color(colors.muted_foreground)
            .child(div().child(t!("map.hint").into_owned()))
            .child(div().child(format!("{status}  {name}{marker}")))
    }

    /// One topic box; the selected topic shows the rename input while renaming.
    pub(crate) fn node_element(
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
}
