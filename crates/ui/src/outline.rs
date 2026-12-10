//! Outline pane: the same tree as an indented, keyboard-friendly list.

use gpui::component::{Icon, IconName, Sizable as _};
use gpui::prelude::*;
use gpui::{Context, div, px};

use crate::mindmap_paint::resolve_color;
use crate::mindmap_view::MindMapView;
use crate::studio::{LINE, MUTED, PANEL, PRIORITY, TEXT, hex};

impl MindMapView {
    /// `wide` fills the editor (outline-only mode); otherwise it is a fixed side column.
    pub(crate) fn outline(&mut self, wide: bool, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let sel = self.editor.selected();
        let lay = self.layout();
        let branch: std::collections::HashMap<_, _> =
            lay.nodes.iter().map(|n| (n.id, n.branch)).collect();
        let rows: Vec<_> = self
            .editor
            .map()
            .visible()
            .into_iter()
            .filter_map(|(id, depth)| {
                let t = self.editor.map().get(id)?;
                let color =
                    resolve_color(self.editor.map(), id, branch.get(&id).copied().unwrap_or(0));
                let has_kids = !t.children.is_empty();
                let chevron = if !has_kids {
                    div().size(px(14.0)).into_any_element()
                } else if t.collapsed {
                    Icon::new(IconName::ChevronRight).small().into_any_element()
                } else {
                    Icon::new(IconName::ChevronDown).small().into_any_element()
                };
                let chip = t.priority.map(|p| {
                    let c = hex(PRIORITY[usize::from(p) % PRIORITY.len()]);
                    div()
                        .px_1p5()
                        .rounded_sm()
                        .text_size(px(10.0))
                        .bg(c.opacity(0.2))
                        .text_color(c)
                        .child(format!("P{p}"))
                });
                Some(
                    div()
                        .id(("ol", id))
                        .flex()
                        .items_center()
                        .gap_2()
                        .h(px(30.0))
                        .pl(px(8.0 + depth as f32 * 18.0))
                        .pr_2()
                        .rounded_md()
                        .cursor_pointer()
                        .text_sm()
                        .text_color(hex(TEXT))
                        .when(id == sel, |d| d.bg(color.opacity(0.16)))
                        .hover(|s| s.bg(hex(TEXT).opacity(0.05)))
                        .child(
                            div()
                                .id(("ol-fold", id))
                                .text_color(hex(MUTED))
                                .child(chevron)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.editor.select(id);
                                    Self::report(this.editor.toggle_collapse());
                                    cx.notify();
                                })),
                        )
                        .child(div().size(px(8.0)).rounded_full().bg(color))
                        .child(div().flex_1().truncate().child(t.title.clone()))
                        .children(chip)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.editor.select(id);
                            this.reveal(id, cx);
                            cx.notify();
                        })),
                )
            })
            .collect();
        div()
            .id("outline")
            .h_full()
            .when(wide, gpui::Styled::flex_1)
            .when(!wide, |d| d.w(px(300.0)).flex_none())
            .p_2()
            .overflow_y_scroll()
            .bg(hex(PANEL))
            .border_r_1()
            .border_color(hex(LINE))
            .children(rows)
    }
}
