//! Floating canvas chrome: tool bar, selection bar, zoom bar, status pill and minimap.

use std::rc::Rc;

use app_core::{Layout, Viewport};
use gpui::component::{Icon, IconName, Sizable as _};
use gpui::prelude::*;
use gpui::{
    AnyElement, BorderStyle, Bounds, Context, Div, Hsla, MouseButton, PathBuilder, SharedString,
    Stateful, canvas, div, fill, outline, point, px, size,
};
use rust_i18n::t;

use crate::mindmap_paint::resolve_color;
use crate::mindmap_view::MindMapView;
use crate::studio::{ACCENT, asset_icon, hex, line, muted, panel, text};

const MAP_W: f32 = 200.0;
const MAP_H: f32 = 124.0;

/// Frosted panel base shared by every floating control.
pub(crate) fn glass() -> Div {
    div()
        .bg(panel().opacity(0.88))
        .border_1()
        .border_color(line())
        .rounded_xl()
        .shadow_lg()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

fn tool(id: &'static str, icon: impl Into<Icon>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .px_3()
        .py_1p5()
        .rounded_lg()
        .cursor_pointer()
        .text_color(muted())
        .hover(|s| s.bg(text().opacity(0.07)).text_color(text()))
        .child(Icon::new(icon).small())
        .child(div().text_size(px(10.0)).child(label.into()))
}

pub(crate) fn icon_button(id: &'static str, icon: IconName) -> Stateful<Div> {
    div()
        .id(id)
        .p_1p5()
        .rounded_md()
        .cursor_pointer()
        .text_color(muted())
        .hover(|s| s.bg(text().opacity(0.07)).text_color(text()))
        .child(Icon::new(icon).small())
}

impl MindMapView {
    pub(crate) fn toolbar(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let sep = || div().w(px(1.0)).h(px(28.0)).mx_1().bg(line());
        div()
            .absolute()
            .top(px(16.0))
            .w_full()
            .flex()
            .justify_center()
            .child(
                glass()
                    .flex()
                    .items_center()
                    .gap_1()
                    .p_1()
                    .child(
                        tool("tb-sibling", IconName::Plus, t!("tool.topic").into_owned())
                            .on_click(cx.listener(|this, _, _, cx| this.add_and_rename(false, cx))),
                    )
                    .child(
                        tool(
                            "tb-child",
                            IconName::Network,
                            t!("tool.subtopic").into_owned(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.add_and_rename(true, cx))),
                    )
                    .child(
                        tool(
                            "tb-boundary",
                            asset_icon("square-dashed"),
                            t!("tool.boundary").into_owned(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            Self::report(this.editor.toggle_boundary());
                            cx.notify();
                        })),
                    )
                    .child(
                        tool(
                            "tb-fold",
                            IconName::ChevronsUpDown,
                            t!("tool.fold").into_owned(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            Self::report(this.editor.toggle_collapse());
                            cx.notify();
                        })),
                    )
                    .child(
                        tool(
                            "tb-delete",
                            IconName::Delete,
                            t!("tool.delete").into_owned(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            Self::report(this.editor.delete_selected());
                            cx.notify();
                        })),
                    )
                    .child(sep())
                    .child(
                        tool(
                            "tb-note",
                            asset_icon("sticky-note"),
                            t!("tool.note").into_owned(),
                        )
                        .on_click(
                            cx.listener(|this, _, window, cx| this.focus_field(false, window, cx)),
                        ),
                    )
                    .child(
                        tool("tb-tag", asset_icon("tag"), t!("tool.tag").into_owned()).on_click(
                            cx.listener(|this, _, window, cx| this.focus_field(true, window, cx)),
                        ),
                    )
                    .child(sep())
                    .child(
                        tool("tb-fit", IconName::Maximize, t!("tool.fit").into_owned())
                            .on_click(cx.listener(|this, _, _, cx| this.fit(cx))),
                    ),
            )
    }

    /// Quick actions floating above the selected topic.
    pub(crate) fn hover_bar(
        &mut self,
        vp: Viewport,
        cx: &mut Context<'_, Self>,
    ) -> Option<AnyElement> {
        if self.renaming {
            return None;
        }
        let n = self.node_box(self.editor.selected())?;
        let (sx, sy) = vp.to_screen(n.x, n.y);
        let chip = |id: &'static str, label: String| {
            div()
                .id(id)
                .px_2()
                .py_0p5()
                .rounded_md()
                .text_size(px(11.0))
                .cursor_pointer()
                .text_color(text())
                .hover(|s| s.bg(hex(ACCENT).opacity(0.35)))
                .child(label)
        };
        Some(
            glass()
                .absolute()
                .left(px(sx))
                .top(px((sy - 38.0).max(4.0)))
                .flex()
                .gap_0p5()
                .p_0p5()
                .rounded_lg()
                .child(
                    chip("hb-sub", t!("tool.sub").into_owned())
                        .on_click(cx.listener(|this, _, _, cx| this.add_and_rename(true, cx))),
                )
                .child(
                    chip("hb-sib", t!("tool.sibling").into_owned())
                        .on_click(cx.listener(|this, _, _, cx| this.add_and_rename(false, cx))),
                )
                .into_any_element(),
        )
    }

    pub(crate) fn zoom_bar(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let pct = format!("{:.0}%", self.vp.zoom * 100.0);
        let hand = self.hand;
        glass()
            .absolute()
            .left(px(16.0))
            .bottom(px(16.0))
            .flex()
            .items_center()
            .p_1()
            .gap_0p5()
            .child(
                icon_button("z-out", IconName::Minus)
                    .on_click(cx.listener(|this, _, w, cx| this.zoom_by(1.0 / 1.2, w, cx))),
            )
            .child(
                div()
                    .w(px(44.0))
                    .text_center()
                    .text_xs()
                    .text_color(text())
                    .child(pct),
            )
            .child(
                icon_button("z-in", IconName::Plus)
                    .on_click(cx.listener(|this, _, w, cx| this.zoom_by(1.2, w, cx))),
            )
            .child(
                icon_button("z-fit", IconName::Maximize)
                    .on_click(cx.listener(|this, _, _, cx| this.fit(cx))),
            )
            .child(div().w(px(1.0)).h(px(16.0)).mx_1().bg(line()))
            .child(
                div()
                    .id("z-hand")
                    .p_1p5()
                    .rounded_md()
                    .cursor_pointer()
                    .text_color(if hand { hex(ACCENT) } else { muted() })
                    .when(hand, |d| d.bg(hex(ACCENT).opacity(0.18)))
                    .hover(|s| s.bg(text().opacity(0.07)))
                    .child(asset_icon("hand").small())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.hand = !this.hand;
                        cx.notify();
                    })),
            )
            .child(
                icon_button("undo", IconName::Undo2).on_click(cx.listener(|this, _, _, cx| {
                    let _ = this.editor.undo();
                    cx.notify();
                })),
            )
            .child(
                icon_button("redo", IconName::Redo2).on_click(cx.listener(|this, _, _, cx| {
                    let _ = this.editor.redo();
                    cx.notify();
                })),
            )
    }

    pub(crate) fn minimap(&self, lay: &Rc<Layout>, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let scale = ((MAP_W - 16.0) / lay.width.max(1.0)).min((MAP_H - 16.0) / lay.height.max(1.0));
        let (ox, oy) = (
            (MAP_W - lay.width * scale) / 2.0,
            (MAP_H - lay.height * scale) / 2.0,
        );
        let colored = lay.nodes.len() <= 3000;
        let map = self.editor.map();
        let rects: Vec<(f32, f32, f32, f32, Hsla)> = lay
            .nodes
            .iter()
            .map(|n| {
                let c = if colored {
                    resolve_color(map, n.id, n.branch)
                } else {
                    muted()
                };
                (
                    ox + n.x * scale,
                    oy + n.y * scale,
                    (n.w * scale).max(2.0),
                    (n.h * scale).max(1.5),
                    c,
                )
            })
            .collect();
        // Branches as thin straight links, so the shape of the map reads at a glance.
        let index = self.cache.as_ref().map(|c| &c.index);
        let links: Vec<(f32, f32, f32, f32, Hsla)> = lay
            .edges
            .iter()
            .filter(|_| colored)
            .filter_map(|&(p, c)| {
                let a = lay.nodes.get(*index?.get(&p)?)?;
                let b = lay.nodes.get(*index?.get(&c)?)?;
                let (from, to) = if b.x > a.x {
                    ((a.x + a.w, a.y + a.h / 2.0), (b.x, b.y + b.h / 2.0))
                } else {
                    ((a.x, a.y + a.h / 2.0), (b.x + b.w, b.y + b.h / 2.0))
                };
                Some((
                    ox + from.0 * scale,
                    oy + from.1 * scale,
                    ox + to.0 * scale,
                    oy + to.1 * scale,
                    resolve_color(map, c, b.branch).opacity(0.55),
                ))
            })
            .collect();
        let b = self.canvas_bounds.get();
        let (vw, vh) = (f32::from(b.size.width), f32::from(b.size.height));
        let (x0, y0, x1, y1) = self.vp.visible_rect(vw, vh);
        let view = (
            ox + x0 * scale,
            oy + y0 * scale,
            (x1 - x0) * scale,
            (y1 - y0) * scale,
        );
        let (lw, lh) = (lay.width, lay.height);
        // Centres the camera on the map point under the pointer.
        let recenter =
            move |this: &mut MindMapView, at: gpui::Point<gpui::Pixels>, w: (f32, f32)| {
                let b = this.canvas_bounds.get();
                let left = b.origin.x + b.size.width - px(16.0 + MAP_W);
                let top = b.origin.y + b.size.height - px(16.0 + MAP_H);
                let (mx, my) = (f32::from(at.x - left), f32::from(at.y - top));
                let (qx, qy) = (
                    ((mx - ox) / scale).clamp(0.0, lw),
                    ((my - oy) / scale).clamp(0.0, lh),
                );
                this.vp.pan_x = w.0 / 2.0 - qx * this.vp.zoom;
                this.vp.pan_y = w.1 / 2.0 - qy * this.vp.zoom;
            };
        glass()
            .id("minimap")
            .absolute()
            .right(px(16.0))
            .bottom(px(16.0))
            .w(px(MAP_W))
            .h(px(MAP_H))
            .overflow_hidden()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.minimap_drag = true;
                    let size = this.view_size(window);
                    recenter(this, e.position, size);
                    cx.notify();
                }),
            )
            .on_mouse_move(
                cx.listener(move |this, e: &gpui::MouseMoveEvent, window, cx| {
                    if !this.minimap_drag {
                        return;
                    }
                    if e.pressed_button != Some(MouseButton::Left) {
                        this.minimap_drag = false;
                        return;
                    }
                    cx.stop_propagation();
                    let size = this.view_size(window);
                    recenter(this, e.position, size);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.minimap_drag = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.minimap_drag = false),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        let o = bounds.origin;
                        for &(x0, y0, x1, y1, c) in &links {
                            let mut b = PathBuilder::stroke(px(1.0));
                            b.move_to(point(o.x + px(x0), o.y + px(y0)));
                            b.line_to(point(o.x + px(x1), o.y + px(y1)));
                            if let Ok(path) = b.build() {
                                window.paint_path(path, c);
                            }
                        }
                        for &(x, y, w, h, c) in &rects {
                            let q =
                                Bounds::new(point(o.x + px(x), o.y + px(y)), size(px(w), px(h)));
                            window.paint_quad(fill(q, c.opacity(0.85)).corner_radii(px(1.0)));
                        }
                        let (vx, vy, vw, vh) = view;
                        let q =
                            Bounds::new(point(o.x + px(vx), o.y + px(vy)), size(px(vw), px(vh)));
                        window.paint_quad(fill(q, hex(ACCENT).opacity(0.10)).corner_radii(px(3.0)));
                        window.paint_quad(
                            outline(q, hex(ACCENT), BorderStyle::Solid).corner_radii(px(3.0)),
                        );
                    },
                )
                .size_full(),
            )
    }
}
