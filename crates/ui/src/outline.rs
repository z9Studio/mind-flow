//! Outline pane: the same tree as an indented, keyboard-friendly list.

use gpui::component::{Icon, IconName, Sizable as _};
use gpui::prelude::*;
use gpui::{Context, div, px};

use crate::mindmap_paint::resolve_color;
use crate::mindmap_view::MindMapView;
use crate::studio::{ACCENT, PRIORITY, hex, line, muted, panel, text};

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
                let tags: Vec<_> = t
                    .tags
                    .iter()
                    .map(|g| {
                        div()
                            .px_1p5()
                            .rounded_sm()
                            .text_size(px(10.0))
                            .bg(hex(ACCENT).opacity(0.16))
                            .text_color(hex(ACCENT))
                            .child(format!("#{g}"))
                    })
                    .collect();
                let done = t.status == Some(app_core::Status::Done);
                let assignee = t.assignee.clone();
                Some(
                    div()
                        .id(("ol", id))
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_h(px(if depth == 0 { 40.0 } else { 30.0 }))
                        .py_1()
                        .pl(px(8.0 + depth as f32 * 18.0))
                        .pr_2()
                        .rounded_md()
                        .cursor_pointer()
                        .when(depth == 0, |d| {
                            d.text_base().font_weight(gpui::FontWeight::SEMIBOLD)
                        })
                        .when(depth != 0, gpui::Styled::text_sm)
                        .text_color(text())
                        .when(id == sel, |d| d.bg(color.opacity(0.16)))
                        .hover(|s| s.bg(text().opacity(0.05)))
                        .child(
                            div()
                                .id(("ol-fold", id))
                                .text_color(muted())
                                .child(chevron)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.editor.select(id);
                                    Self::report(this.editor.toggle_collapse());
                                    cx.notify();
                                })),
                        )
                        .child(if done {
                            div().text_color(hex(0x0041_c183)).child("✓")
                        } else {
                            div().size(px(8.0)).rounded_full().bg(color)
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .when(done, |d| d.line_through().text_color(muted()))
                                        .child(t.title.clone()),
                                )
                                .when_some(
                                    t.note.lines().next().filter(|l| !l.trim().is_empty()),
                                    |d, note| {
                                        d.child(
                                            div()
                                                .truncate()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::NORMAL)
                                                .text_color(muted())
                                                .child(note.to_owned()),
                                        )
                                    },
                                ),
                        )
                        .children(tags)
                        .when(!assignee.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(muted())
                                    .child(format!("@{assignee}")),
                            )
                        })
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
            .bg(panel())
            .border_r_1()
            .border_color(line())
            .children(rows)
    }
}
