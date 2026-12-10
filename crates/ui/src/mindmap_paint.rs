//! Canvas rendering: dot grid and curved branches on one GPU canvas, topics as culled elements.

use app_core::{MindMap, NodeBox, TopicId, Viewport};
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, BoxShadow, Context, FontWeight, Hsla, MouseButton, PathBuilder, Pixels,
    Point, Window, canvas, div, fill, point, px, size,
};

use crate::mindmap_view::MindMapView;
use crate::studio::{PRIORITY, bg, dot, hex, text, topic_color};

/// One visible branch segment in canvas-local screen pixels.
struct Edge {
    a: (f32, f32),
    b: (f32, f32),
    width: f32,
    color: Hsla,
    knot: bool,
}

/// Colour of a topic: its own override, else the nearest ancestor's, else its branch colour.
pub(crate) fn resolve_color(map: &MindMap, id: TopicId, branch: usize) -> Hsla {
    let mut cur = map.get(id);
    while let Some(t) = cur {
        if t.color.is_some() {
            return topic_color(t.color, branch);
        }
        cur = t.parent.and_then(|p| map.get(p));
    }
    topic_color(None, branch)
}

fn stroke(window: &mut Window, o: Point<Pixels>, e: &Edge, width: f32, color: Hsla) {
    let at = |x: f32, y: f32| point(o.x + px(x), o.y + px(y));
    let dx = (e.b.0 - e.a.0) * 0.5;
    let mut b = PathBuilder::stroke(px(width));
    b.move_to(at(e.a.0, e.a.1));
    b.cubic_bezier_to(
        at(e.b.0, e.b.1),
        at(e.a.0 + dx, e.a.1),
        at(e.b.0 - dx, e.b.1),
    );
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_scene(window: &mut Window, bounds: Bounds<Pixels>, vp: Viewport, edges: &[Edge]) {
    let o = bounds.origin;
    let (bw, bh) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let step = 26.0 * vp.zoom;
    if step >= 9.0 && (bw / step) * (bh / step) < 5000.0 {
        let dot = dot();
        let mut y = vp.pan_y.rem_euclid(step);
        while y < bh {
            let mut x = vp.pan_x.rem_euclid(step);
            while x < bw {
                let q = Bounds::new(
                    point(o.x + px(x - 1.0), o.y + px(y - 1.0)),
                    size(px(2.0), px(2.0)),
                );
                window.paint_quad(fill(q, dot).corner_radii(px(1.0)));
                x += step;
            }
            y += step;
        }
    }
    for e in edges {
        stroke(window, o, e, e.width * 4.0, e.color.opacity(0.10));
        stroke(window, o, e, e.width, e.color.opacity(0.85));
        if e.knot {
            let (mx, my) = (f32::midpoint(e.a.0, e.b.0), f32::midpoint(e.a.1, e.b.1));
            let r = 4.0;
            let q = Bounds::new(
                point(o.x + px(mx - r), o.y + px(my - r)),
                size(px(r * 2.0), px(r * 2.0)),
            );
            window.paint_quad(fill(q, e.color).corner_radii(px(r)));
        }
    }
}

impl MindMapView {
    pub(crate) fn canvas_area(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> impl IntoElement {
        let lay = self.layout();
        if self.fit_pending {
            let (w, h) = self.view_size(window);
            if self.canvas_bounds.get().size.width > px(1.0) {
                self.vp.fit(lay.width, lay.height, w, h);
                self.fit_pending = false;
            } else {
                window.request_animation_frame();
            }
        }
        let (w, h) = self.view_size(window);
        let vp = self.vp;
        let present = self.mode == crate::mindmap_view::ViewMode::Present;
        let (rx0, ry0, rx1, ry1) = vp.visible_rect(w, h);
        let on_screen = |n: &NodeBox| {
            n.x + n.w >= rx0 - 40.0
                && n.x <= rx1 + 40.0
                && n.y + n.h >= ry0 - 40.0
                && n.y <= ry1 + 40.0
        };
        let map = self.editor.map();
        let index = self.cache.as_ref().map(|c| &c.index);

        let edges: Vec<Edge> = lay
            .edges
            .iter()
            .filter_map(|&(p, c)| {
                let (a, b) = (
                    lay.nodes.get(*index?.get(&p)?)?,
                    lay.nodes.get(*index?.get(&c)?)?,
                );
                if !on_screen(a) && !on_screen(b) {
                    return None;
                }
                let (from, to) = if b.x > a.x {
                    ((a.x + a.w, a.y + a.h / 2.0), (b.x, b.y + b.h / 2.0))
                } else {
                    ((a.x, a.y + a.h / 2.0), (b.x + b.w, b.y + b.h / 2.0))
                };
                Some(Edge {
                    a: vp.to_screen(from.0, from.1),
                    b: vp.to_screen(to.0, to.1),
                    width: (if b.depth == 1 { 3.2 } else { 2.0 }) * vp.zoom.clamp(0.5, 1.6),
                    color: resolve_color(map, c, b.branch),
                    knot: b.depth == 1,
                })
            })
            .collect();
        let nodes: Vec<AnyElement> = lay
            .nodes
            .iter()
            .filter(|n| on_screen(n))
            .filter_map(|n| self.node_element(n, vp, cx))
            .collect();
        let bounds_cell = self.canvas_bounds.clone();
        let scene = canvas(
            move |bounds, _, _| {
                bounds_cell.set(bounds);
                bounds
            },
            move |_, bounds, window, _| paint_scene(window, bounds, vp, &edges),
        )
        .absolute()
        .size_full();

        div()
            .id("canvas")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(bg())
            .on_scroll(cx.listener(|this, e, _, cx| this.on_scroll(e, cx)))
            .on_pinch(cx.listener(|this, e, _, cx| this.on_pinch(e, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &gpui::MouseDownEvent, window, cx| {
                    this.drag_start(e.position);
                    if !this.renaming {
                        this.focus_handle.focus(window, cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, e, _, cx| this.drag_move(e, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag = None),
            )
            .child(scene)
            .children(nodes)
            .when(!present, |d| {
                d.children(self.hover_bar(vp, cx))
                    .child(self.toolbar(cx))
                    .child(self.minimap(&lay, cx))
            })
            .when(present, |d| {
                d.child(self.present_bar(cx)).child(self.filmstrip(cx))
            })
            .when(!present, |d| d.child(self.zoom_bar(cx)))
            .when(!present, |d| d.children(self.status_pill()))
    }

    /// One topic box; the selected topic shows the rename input while renaming.
    fn node_element(
        &self,
        n: &NodeBox,
        vp: Viewport,
        cx: &mut Context<'_, Self>,
    ) -> Option<AnyElement> {
        let topic = self.editor.map().get(n.id)?;
        let id = n.id;
        let z = vp.zoom;
        let color = resolve_color(self.editor.map(), id, n.branch);
        let selected = id == self.editor.selected();
        let root = n.depth == 0;
        let (sx, sy) = vp.to_screen(n.x, n.y);
        let font = ((if root { 16.0 } else { 13.0 }) * z).max(1.0);
        let body = if selected && self.renaming {
            self.rename.clone().into_any_element()
        } else {
            let chip = topic.priority.map(|p| {
                div()
                    .px(px(5.0 * z))
                    .rounded(px(4.0 * z))
                    .text_size(px((10.0 * z).max(1.0)))
                    .bg(hex(PRIORITY[usize::from(p) % PRIORITY.len()]).opacity(0.22))
                    .text_color(hex(PRIORITY[usize::from(p) % PRIORITY.len()]))
                    .child(format!("P{p}"))
            });
            div()
                .flex()
                .items_center()
                .gap(px(6.0 * z))
                .children(chip)
                .child(topic.title.clone())
                .into_any_element()
        };
        let kids = (topic.collapsed && !topic.children.is_empty()).then_some(topic.children.len());
        Some(
            div()
                .id(("node", id))
                .opacity(
                    if self.mode == crate::mindmap_view::ViewMode::Present
                        && !self.present_set.contains(&id)
                    {
                        0.18
                    } else {
                        1.0
                    },
                )
                .absolute()
                .left(px(sx))
                .top(px(sy))
                .w(px(n.w * z))
                .h(px(n.h * z))
                .rounded(px((if root { 14.0 } else { 10.0 }) * z))
                .border_1()
                .border_color(color.opacity(if selected { 1.0 } else { 0.55 }))
                .bg(color.opacity(if root { 0.22 } else { 0.12 }))
                .when(selected, |d| {
                    d.shadow(vec![BoxShadow {
                        color: color.opacity(0.5),
                        offset: point(px(0.0), px(0.0)),
                        blur_radius: px(22.0),
                        spread_radius: px(1.0),
                        inset: false,
                    }])
                })
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(px(font))
                .text_color(text())
                .when(root, |d| d.font_weight(FontWeight::SEMIBOLD))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, e, _, cx| this.on_node_click(id, e, cx)))
                .child(body)
                .when_some(kids, |d, count| {
                    d.child(
                        div()
                            .absolute()
                            .right(px(4.0 * z))
                            .text_size(px((10.0 * z).max(1.0)))
                            .text_color(color)
                            .child(format!("+{count}")),
                    )
                })
                .into_any_element(),
        )
    }
}
