//! Canvas rendering: dot grid and curved branches on one GPU canvas, topics as culled elements.

use app_core::layout::{BADGE_ROW, V_GAP};
use app_core::{DropAt, MindMap, NodeBox, TopicId, Viewport};
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, Context, Hsla, MouseButton, PathBuilder, Pixels, Point, Window, canvas,
    div, fill, point, px, size,
};

use crate::mindmap_node::Zone;
use crate::mindmap_view::MindMapView;
use crate::studio::{ACCENT, bg, dot, hex, topic_color};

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

fn paint_scene(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    vp: Viewport,
    edges: &[Edge],
    zones: &[Zone],
    ghosts: &[Zone],
    guide: Option<(f32, f32, f32)>,
) {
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
    for z in zones.iter().chain(ghosts) {
        crate::mindmap_node::paint_zone(window, o, z);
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
    // Insertion guide for "place beside" drops: an accent line capped with dots.
    if let Some((x0, x1, y)) = guide {
        let c = hex(ACCENT);
        let line = Bounds::new(
            point(o.x + px(x0), o.y + px(y - 1.5)),
            size(px(x1 - x0), px(3.0)),
        );
        window.paint_quad(fill(line, c).corner_radii(px(1.5)));
        for x in [x0, x1] {
            let dot = Bounds::new(
                point(o.x + px(x - 4.5), o.y + px(y - 4.5)),
                size(px(9.0), px(9.0)),
            );
            window.paint_quad(fill(dot, c).corner_radii(px(4.5)));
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
        let lift = self.lift();
        let off = lift.as_ref().map_or((0.0, 0.0), |l| l.offset);
        let moving = |id: TopicId| lift.as_ref().is_some_and(|l| l.all.contains(&id));
        // Carried topics follow the pointer, their branches stretching after them.
        let moved: Option<Vec<NodeBox>> = lift.as_ref().map(|_| {
            lay.nodes
                .iter()
                .map(|n| {
                    if moving(n.id) {
                        NodeBox {
                            x: n.x + off.0,
                            y: n.y + off.1,
                            ..*n
                        }
                    } else {
                        *n
                    }
                })
                .collect()
        });
        let shown: &[NodeBox] = moved.as_deref().unwrap_or(&lay.nodes);
        let map = self.editor.map();
        let index = self.cache.as_ref().map(|c| &c.index);
        // Where the carried topics would attach if dropped now.
        let new_parent = self.drop.and_then(|at| match at {
            DropAt::Into(t) => Some(t),
            DropAt::Before(t) | DropAt::After(t) => map.get(t).and_then(|k| k.parent),
        });
        let carried_top = |id: TopicId| lift.as_ref().is_some_and(|l| l.tops.contains(&id));

        let edges: Vec<Edge> = lay
            .edges
            .iter()
            .filter_map(|&(p, c)| {
                let preview = new_parent.filter(|_| carried_top(c));
                let (a, b) = (
                    shown.get(*index?.get(&preview.unwrap_or(p))?)?,
                    shown.get(*index?.get(&c)?)?,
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
                    color: if preview.is_some() {
                        hex(ACCENT)
                    } else {
                        resolve_color(map, c, b.branch)
                    },
                    knot: b.depth == 1,
                })
            })
            .collect();
        let root_cx = lay.nodes.first().map_or(0.0, |r| r.x + r.w / 2.0);
        let (still, lifted): (Vec<&NodeBox>, Vec<&NodeBox>) = shown
            .iter()
            .filter(|n| on_screen(n))
            .partition(|n| !moving(n.id));
        let nodes: Vec<AnyElement> = still
            .into_iter()
            .map(|n| (n, false))
            .chain(lifted.into_iter().map(|n| (n, true)))
            .filter_map(|(n, up)| self.node_element(n, vp, root_cx, up, cx))
            .collect();
        let zones = self.zones(&lay, vp, lift.as_ref());
        let labels = self.zone_labels(&zones);
        // Dashed outlines mark where the carried topics came from.
        let ghosts: Vec<Zone> = lift.as_ref().map_or_else(Vec::new, |l| {
            l.tops
                .iter()
                .filter_map(|&id| {
                    let n = lay.nodes.get(*index?.get(&id)?)?;
                    let (x, y) = vp.to_screen(n.x, n.y);
                    Some(Zone {
                        x,
                        y,
                        w: n.w * vp.zoom,
                        h: n.h * vp.zoom,
                        color: resolve_color(map, id, n.branch),
                        title: String::new(),
                    })
                })
                .collect()
        });
        let guide = self.drop.and_then(|at| {
            let (t, after) = match at {
                DropAt::Before(t) => (t, false),
                DropAt::After(t) => (t, true),
                DropAt::Into(_) => return None,
            };
            let n = lay.nodes.get(*index?.get(&t)?)?;
            let chips = if map.has_badges(t) { BADGE_ROW } else { 0.0 };
            let y = if after {
                n.y + n.h + chips + V_GAP / 2.0
            } else {
                n.y - V_GAP / 2.0
            };
            let ((x0, sy), (x1, _)) = (vp.to_screen(n.x, y), vp.to_screen(n.x + n.w, y));
            Some((x0, x1, sy))
        });
        let marquee = self.marquee;
        // The quick-add bar belongs to one topic; with a group it would only cover neighbours.
        let single = self.editor.selection().len() == 1;
        let bounds_cell = self.canvas_bounds.clone();
        let scene = canvas(
            move |bounds, _, _| {
                bounds_cell.set(bounds);
                bounds
            },
            move |_, bounds, window, _| {
                paint_scene(window, bounds, vp, &edges, &zones, &ghosts, guide);
            },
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
            .when(self.hand, |d| d.cursor(gpui::CursorStyle::OpenHand))
            .on_scroll(cx.listener(|this, e, _, cx| this.on_scroll(e, cx)))
            .on_pinch(cx.listener(|this, e, _, cx| this.on_pinch(e, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &gpui::MouseDownEvent, window, cx| {
                    if e.modifiers.shift && !this.hand {
                        this.marquee_start(e.position);
                    } else {
                        this.drag_start(e.position);
                    }
                    if !this.renaming {
                        this.focus_handle.focus(window, cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, e, _, cx| {
                this.node_drag_move(e, cx);
                this.marquee_move(e, cx);
                this.drag_move(e, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.node_drag_end(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.node_drag_end(cx)),
            )
            .child(scene)
            .children(labels)
            .children(nodes)
            .children(marquee.map(|m| {
                let (x, y) = (m.from.0.min(m.cur.0), m.from.1.min(m.cur.1));
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px((m.from.0 - m.cur.0).abs()))
                    .h(px((m.from.1 - m.cur.1).abs()))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(hex(ACCENT))
                    .bg(hex(ACCENT).opacity(0.10))
            }))
            .when(!present && lift.is_none() && single, |d| {
                d.children(self.hover_bar(vp, cx)).child(self.toolbar(cx))
            })
            .when(!present, |d| d.child(self.minimap(&lay, cx)))
            .when(present, |d| {
                d.child(self.present_bar(cx)).child(self.filmstrip(cx))
            })
            .when(!present, |d| d.child(self.zoom_bar(cx)))
    }
}
