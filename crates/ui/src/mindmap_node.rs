//! Topic boxes and boundary zones on the canvas: styled boxes, chips, the central topic card.

use app_core::{NodeBox, Status, Viewport, boundary_rects};
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, BoxShadow, Context, FontWeight, Hsla, MouseButton, PathBuilder, Pixels,
    Window, canvas, div, fill, point, px, size,
};

use crate::mindmap_paint::resolve_color;
use crate::mindmap_view::{MindMapView, ViewMode};
use crate::studio::{ACCENT, AMBER, BRANCHES, GREEN, PRIORITY, hex, muted, panel, text};

/// A dashed boundary region in canvas-local screen pixels.
pub(crate) struct Zone {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: Hsla,
    pub title: String,
}

/// Fills the zone softly and draws its dashed outline with small quads.
pub(crate) fn paint_zone(window: &mut Window, o: gpui::Point<Pixels>, z: &Zone) {
    let q = Bounds::new(point(o.x + px(z.x), o.y + px(z.y)), size(px(z.w), px(z.h)));
    window.paint_quad(fill(q, z.color.opacity(0.07)).corner_radii(px(14.0)));
    let (dash, gap, t) = (8.0_f32, 6.0_f32, 1.6_f32);
    let mut seg = |x: f32, y: f32, w: f32, h: f32| {
        let r = Bounds::new(point(o.x + px(x), o.y + px(y)), size(px(w), px(h)));
        window.paint_quad(fill(r, z.color.opacity(0.7)));
    };
    let mut x = z.x;
    while x < z.x + z.w {
        let w = dash.min(z.x + z.w - x);
        seg(x, z.y, w, t);
        seg(x, z.y + z.h - t, w, t);
        x += dash + gap;
    }
    let mut y = z.y;
    while y < z.y + z.h {
        let h = dash.min(z.y + z.h - y);
        seg(z.x, y, t, h);
        seg(z.x + z.w - t, y, t, h);
        y += dash + gap;
    }
}

fn chip(z: f32, color: Hsla, label: String) -> gpui::Div {
    div()
        .px(px(6.0 * z))
        .py(px(1.0 * z))
        .rounded(px(5.0 * z))
        .border_1()
        .border_color(color.opacity(0.45))
        .bg(color.opacity(0.10))
        .text_size(px((10.5 * z).max(1.0)))
        .text_color(color)
        .whitespace_nowrap()
        .child(label)
}

/// Circular completion ring: a faint track plus a stroked arc.
fn ring(z: f32, pct: u32, color: Hsla) -> impl IntoElement {
    let d = 18.0 * z;
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let c = bounds.center();
            let r = d / 2.0 - 1.5 * z;
            let arc = |from: f32, to: f32, col: Hsla, window: &mut Window| {
                let steps = 40;
                let mut b = PathBuilder::stroke(px(2.4 * z));
                for i in 0..=steps {
                    let a = -std::f32::consts::FRAC_PI_2
                        + (from + (to - from) * i as f32 / steps as f32) * std::f32::consts::TAU;
                    let p = point(c.x + px(r * a.cos()), c.y + px(r * a.sin()));
                    if i == 0 {
                        b.move_to(p);
                    } else {
                        b.line_to(p);
                    }
                }
                if let Ok(path) = b.build() {
                    window.paint_path(path, col);
                }
            };
            arc(0.0, 1.0, color.opacity(0.2), window);
            arc(0.0, pct as f32 / 100.0, color, window);
        },
    )
    .size(px(d))
}

impl MindMapView {
    /// Boundary regions of the shown map, padded and mapped to screen pixels.
    pub(crate) fn zones(
        &self,
        lay: &app_core::Layout,
        vp: Viewport,
        lift: Option<&crate::mindmap_dnd::Lift>,
    ) -> Vec<Zone> {
        let map = self.editor.map();
        let branch: std::collections::HashMap<_, _> =
            lay.nodes.iter().map(|n| (n.id, n.branch)).collect();
        boundary_rects(map, lay)
            .into_iter()
            .map(|(id, x, y, w, h)| {
                let pad = 12.0;
                // A region around a carried topic travels with it.
                let (dx, dy) = lift
                    .filter(|l| l.all.contains(&id))
                    .map_or((0.0, 0.0), |l| l.offset);
                let (sx, sy) = vp.to_screen(x + dx - pad, y + dy - pad - 14.0);
                Zone {
                    x: sx,
                    y: sy,
                    w: (w + 2.0 * pad) * vp.zoom,
                    h: (h + 2.0 * pad + 14.0) * vp.zoom,
                    color: resolve_color(map, id, branch.get(&id).copied().unwrap_or(0)),
                    title: map.get(id).map_or_else(String::new, |t| t.title.clone()),
                }
            })
            .collect()
    }

    /// Title tabs for the boundary zones, hung off each zone's top-right corner.
    pub(crate) fn zone_labels(&self, zones: &[Zone]) -> Vec<AnyElement> {
        zones
            .iter()
            .map(|z| {
                div()
                    .absolute()
                    .left(px(z.x + z.w - 160.0 - 6.0))
                    .top(px(z.y + 4.0))
                    .w(px(160.0))
                    .flex()
                    .justify_end()
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded_t_md()
                            .text_xs()
                            .bg(z.color.opacity(0.22))
                            .text_color(z.color)
                            .child(z.title.clone()),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// One topic box; the selected topic shows the rename input while renaming.
    pub(crate) fn node_element(
        &self,
        n: &NodeBox,
        vp: Viewport,
        root_cx: f32,
        lifted: bool,
        cx: &mut Context<'_, Self>,
    ) -> Option<AnyElement> {
        let map = self.editor.map();
        let topic = map.get(n.id)?;
        let id = n.id;
        let z = vp.zoom;
        let color = resolve_color(map, id, n.branch);
        let selected = self.editor.is_selected(id);
        let root = n.depth == 0;
        let (sx, sy) = vp.to_screen(n.x, n.y);
        let drop_here = self.drop == Some(app_core::DropAt::Into(id));
        let font = ((if root { 17.0 } else { 13.0 }) * z).max(1.0);
        let done = topic.status == Some(Status::Done);

        let title = if selected && self.renaming {
            self.rename.clone().into_any_element()
        } else {
            div()
                .when(done, |d| d.text_color(muted()))
                .child(topic.title.clone())
                .into_any_element()
        };
        let pct = if root { map.completion_percent() } else { None };
        let subtitle = root
            .then(|| topic.note.lines().next().filter(|l| !l.trim().is_empty()))
            .flatten();
        let body = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(3.0 * z))
            .child(title)
            .when_some(subtitle, |d, s| {
                d.child(
                    div()
                        .text_size(px(12.0 * z))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(muted())
                        .child(s.to_owned()),
                )
            })
            .when_some(pct, |d, p| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0 * z))
                        .text_size(px(12.0 * z))
                        .font_weight(FontWeight::NORMAL)
                        .child(ring(z, p, hex(GREEN)))
                        .child(format!("{p}% Complete")),
                )
            });

        // Style presets: 0 outline, 1 glow, 2 solid, 3 flat.
        let (border, fill_c, glow) = match topic.style {
            1 => (color, color.opacity(0.14), true),
            2 => (color, color.opacity(0.85), false),
            3 => (gpui::transparent_black(), color.opacity(0.22), false),
            _ => (color.opacity(0.8), color.opacity(0.10), false),
        };
        let mut shadows = Vec::new();
        if root {
            for (i, c) in BRANCHES.iter().take(4).enumerate() {
                let (dx, dy) = [(-8.0, -5.0), (8.0, -5.0), (8.0, 5.0), (-8.0, 5.0)][i];
                shadows.push(BoxShadow {
                    color: hex(*c).opacity(0.35),
                    offset: point(px(dx * z), px(dy * z)),
                    blur_radius: px(26.0 * z),
                    spread_radius: px(0.0),
                    inset: false,
                });
            }
        } else if lifted {
            // Floating above the canvas while carried.
            shadows.push(BoxShadow {
                color: gpui::black().opacity(0.55),
                offset: point(px(0.0), px(10.0 * z)),
                blur_radius: px(28.0 * z),
                spread_radius: px(0.0),
                inset: false,
            });
        } else if selected || glow {
            shadows.push(BoxShadow {
                color: color.opacity(if selected { 0.55 } else { 0.30 }),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(22.0 * z),
                spread_radius: px(1.0),
                inset: false,
            });
        }

        let chip_row = {
            let mut row: Vec<gpui::Div> = Vec::new();
            if let Some(st) = topic.status {
                let (g, label, c) = match st {
                    Status::Todo => ("○", "To do", muted()),
                    Status::InProgress => ("◔", "In Progress", hex(AMBER)),
                    Status::Done => ("✓", "Done", hex(GREEN)),
                };
                row.push(chip(z, c, format!("{g} {label}")));
            }
            let (d, total) = map.child_progress(id);
            if total > 0
                && topic
                    .children
                    .iter()
                    .any(|&c| map.get(c).is_some_and(|k| k.status.is_some()))
            {
                row.push(chip(z, muted(), format!("☑ {d}/{total}")));
            }
            for g in &topic.tags {
                row.push(chip(z, hex(ACCENT), format!("⚑ {g}")));
            }
            row
        };
        let prio = topic.priority.map(|p| {
            let c = hex(PRIORITY[usize::from(p) % PRIORITY.len()]);
            // Outside the edge that leads away from the centre, so it never sits on a branch line.
            let away_left = n.x + n.w / 2.0 < root_cx;
            let d = div().absolute().top(px((n.h / 2.0 - 9.0) * z));
            let d = if away_left {
                d.left(px(-34.0 * z))
            } else {
                d.left(px((n.w + 6.0) * z))
            };
            d.child(chip(z, c, format!("P{p}")))
        });
        let kids = (topic.collapsed && !topic.children.is_empty()).then_some(topic.children.len());
        let dim = self.mode == ViewMode::Present && !self.present_set.contains(&id);

        Some(
            div()
                .id(("node", id))
                .opacity(if dim {
                    0.18
                } else if lifted {
                    0.88
                } else {
                    1.0
                })
                .absolute()
                .left(px(sx))
                .top(px(sy))
                .w(px(n.w * z))
                .h(px(n.h * z))
                .rounded(px((if root { 18.0 } else { 10.0 }) * z))
                .border(px(if root { 1.6 } else { 1.0 }))
                .border_color(if drop_here {
                    hex(ACCENT)
                } else if root {
                    text().opacity(0.8)
                } else {
                    border
                })
                .bg(if root { panel() } else { fill_c })
                .shadow(shadows)
                .flex()
                .items_center()
                .justify_center()
                .whitespace_nowrap()
                .text_size(px(font))
                .text_color(if topic.style == 2 && !root {
                    hex(0x000a_0c10)
                } else {
                    text()
                })
                .when(root || n.depth == 1, |d| {
                    d.font_weight(FontWeight::SEMIBOLD)
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        if this.hand {
                            this.drag_start(e.position);
                        } else {
                            this.node_press(id, e.modifiers, e.position);
                        }
                        cx.notify();
                    }),
                )
                .when(self.hand, |d| d.cursor(gpui::CursorStyle::OpenHand))
                .on_click(cx.listener(move |this, e, _, cx| this.on_node_click(id, e, cx)))
                .child(body)
                .children(prio)
                .when(!chip_row.is_empty(), |d| {
                    d.child(
                        div()
                            .absolute()
                            .top(px((n.h + 5.0) * z))
                            .left_0()
                            .flex()
                            .gap(px(5.0 * z))
                            .children(chip_row),
                    )
                })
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
