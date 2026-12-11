//! Timeline view: topics with dates as bars on a day grid; drag a bar to move its dates.

use std::collections::HashMap;

use app_core::{TopicId, format_day, today};
use gpui::prelude::*;
use gpui::{Context, MouseButton, MouseMoveEvent, div, px};
use rust_i18n::t;

use crate::mindmap_paint::resolve_color;
use crate::mindmap_view::MindMapView;
use crate::studio::{ACCENT, hex, line, muted, panel, text};

const DAY_W: f32 = 30.0;
const ROW_H: f32 = 36.0;
const HEAD_H: f32 = 40.0;
/// Empty days kept on each side of the scheduled range.
const PAD_DAYS: i32 = 4;
/// The grid is never narrower than this, so a lone one-day task is not a lonely sliver.
const MIN_SPAN: i32 = 35;
/// Beyond this many days the weekly grid would be hundreds of elements; it thins out instead.
const GRID_DAYS: i32 = 400;
/// Bars narrower than this carry their title beside them instead of inside.
const LABEL_FITS: f32 = 120.0;

/// A bar being dragged: where the pointer started and how many whole days it has moved.
#[derive(Clone, Copy)]
pub(crate) struct BarDrag {
    id: TopicId,
    from_x: f32,
    days: i32,
}

impl MindMapView {
    /// Moves the dragged bar's dates; the bar follows the pointer a day at a time.
    fn bar_drag_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<'_, Self>) {
        let Some(mut d) = self.tl_drag else { return };
        if e.pressed_button != Some(MouseButton::Left) {
            self.tl_drag = None;
            return;
        }
        // Pointer travel is a few thousand pixels at most, far inside i32.
        #[allow(clippy::cast_possible_truncation)]
        let days = ((f32::from(e.position.x) - d.from_x) / DAY_W).round() as i32;
        d.days = days;
        self.tl_drag = Some(d);
        cx.notify();
    }

    fn bar_drag_end(&mut self, cx: &mut Context<'_, Self>) {
        let Some(d) = self.tl_drag.take() else { return };
        if d.days == 0 {
            return;
        }
        let Some(t) = self.editor.map().get(d.id) else {
            return;
        };
        let (start, end) = (t.start.map(|s| s + d.days), t.end.map(|e| e + d.days));
        let prev = self.editor.selection();
        self.editor.select(d.id);
        Self::report(self.editor.set_dates(start, end));
        self.editor.restore_selection(&prev);
        cx.notify();
    }

    pub(crate) fn timeline(&mut self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let map = self.editor.map();
        let mut rows = map.scheduled();
        let unscheduled = map.len() - rows.len();
        let pane = || {
            div()
                .id("timeline")
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .bg(crate::studio::bg())
        };
        if rows.is_empty() {
            return pane()
                .items_center()
                .justify_center()
                .gap_3()
                .text_color(text())
                .child(
                    div()
                        .text_lg()
                        .child(t!("timeline.empty_title").into_owned()),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(muted())
                        .child(t!("timeline.empty_hint").into_owned()),
                )
                .child(
                    div()
                        .id("tl-schedule")
                        .px_3()
                        .py_1p5()
                        .rounded_lg()
                        .cursor_pointer()
                        .text_sm()
                        .bg(hex(ACCENT))
                        .text_color(hex(0x00ff_ffff))
                        .child(t!("timeline.schedule").into_owned())
                        .on_click(cx.listener(|this, _, _, cx| {
                            let now = today();
                            Self::report(this.editor.set_dates(Some(now), Some(now + 6)));
                            cx.notify();
                        })),
                )
                .into_any_element();
        }

        let sel = self.editor.selected();
        let drag = self.tl_drag;
        if let Some(d) = drag {
            for r in &mut rows {
                if r.0 == d.id {
                    r.1 += d.days;
                    r.2 += d.days;
                }
            }
        }
        let now = today();
        let first = rows.iter().map(|r| r.1).min().unwrap_or(now).min(now) - PAD_DAYS;
        let last = rows.iter().map(|r| r.2).max().unwrap_or(now).max(now) + PAD_DAYS;
        let last = last.max(first + MIN_SPAN - 1);
        let days = last - first + 1;
        let x_of = |day: i32| (day - first) as f32 * DAY_W;
        let height = HEAD_H + rows.len() as f32 * ROW_H + 12.0;

        let lay = self.layout();
        let branch: HashMap<TopicId, usize> = lay.nodes.iter().map(|n| (n.id, n.branch)).collect();
        let map = self.editor.map();

        // Weekend shading and a labelled line at every Monday (thinned out for huge ranges).
        let step = (days / GRID_DAYS + 1) * 7;
        let mut grid = Vec::new();
        for day in first..=last {
            let weekday = (day + 3).rem_euclid(7); // 1970-01-01 was a Thursday; 0 = Monday
            if days <= GRID_DAYS && weekday >= 5 {
                grid.push(
                    div()
                        .absolute()
                        .left(px(x_of(day)))
                        .top(px(HEAD_H))
                        .w(px(DAY_W))
                        .h(px(height - HEAD_H))
                        .bg(text().opacity(0.035))
                        .into_any_element(),
                );
            }
            if weekday == 0 && (day - first) % step < 7 {
                grid.push(
                    div()
                        .absolute()
                        .left(px(x_of(day)))
                        .top_0()
                        .h(px(height))
                        .border_l_1()
                        .border_color(line())
                        .pl_1()
                        .pt_2()
                        .text_size(px(10.0))
                        .text_color(muted())
                        .child(format_day(day).split_at(5).1.to_owned())
                        .into_any_element(),
                );
            }
        }

        let bars: Vec<_> = rows
            .iter()
            .enumerate()
            .filter_map(|(i, &(id, from, to))| {
                let t = map.get(id)?;
                let color = resolve_color(map, id, branch.get(&id).copied().unwrap_or(0));
                let width = ((to - from + 1) as f32 * DAY_W - 3.0).max(DAY_W - 3.0);
                let (left, top) = (x_of(from), HEAD_H + i as f32 * ROW_H + 5.0);
                let done = t.status == Some(app_core::Status::Done);
                let title = if done {
                    format!("✓ {}", t.title)
                } else {
                    t.title.clone()
                };
                let inside = width >= LABEL_FITS;
                let selected = sel == id;
                let lifted = drag.is_some_and(|d| d.id == id);
                let bar = div()
                    .id(gpui::SharedString::from(format!("bar-{id}")))
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(width))
                    .h(px(ROW_H - 10.0))
                    .rounded_md()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .px_2()
                    .cursor(gpui::CursorStyle::OpenHand)
                    .border_1()
                    .border_color(if selected { text() } else { color })
                    .bg(color.opacity(if done { 0.14 } else { 0.30 }))
                    .when(lifted, |d| d.opacity(0.8))
                    .text_size(px(12.0))
                    .text_color(text())
                    .when(inside, |d| d.child(title.clone()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.editor.select(id);
                            this.tl_drag = Some(BarDrag {
                                id,
                                from_x: f32::from(e.position.x),
                                days: 0,
                            });
                            this.focus_handle.focus(window, cx);
                            cx.notify();
                        }),
                    );
                let outside = (!inside).then(|| {
                    div()
                        .absolute()
                        .left(px(left + width + 6.0))
                        .top(px(top))
                        .h(px(ROW_H - 10.0))
                        .flex()
                        .items_center()
                        .text_size(px(12.0))
                        .text_color(muted())
                        .child(title)
                });
                Some((bar, outside))
            })
            .collect();

        let today_line = div()
            .absolute()
            .left(px(x_of(now) + DAY_W / 2.0 - 1.0))
            .top_0()
            .h(px(height))
            .w(px(2.0))
            .bg(hex(ACCENT).opacity(0.8))
            .child(
                div()
                    .absolute()
                    .left(px(-14.0))
                    .top(px(HEAD_H - 16.0))
                    .px_1()
                    .rounded_sm()
                    .whitespace_nowrap()
                    .text_size(px(9.0))
                    .bg(hex(ACCENT))
                    .text_color(hex(0x00ff_ffff))
                    .child(t!("timeline.today").into_owned()),
            );

        let mut grid_area = div()
            .relative()
            .w(px(x_of(last + 1)))
            .h(px(height))
            .children(grid)
            .child(today_line);
        for (bar, outside) in bars {
            grid_area = grid_area.child(bar).children(outside);
        }

        pane()
            .child(
                div()
                    .id("timeline-scroll")
                    .flex_1()
                    .overflow_scroll()
                    .on_mouse_move(cx.listener(|this, e, _, cx| this.bar_drag_move(e, cx)))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.bar_drag_end(cx)),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.bar_drag_end(cx)),
                    )
                    .child(grid_area),
            )
            .when(unscheduled > 0, |d| {
                d.child(
                    div()
                        .px_4()
                        .py_2()
                        .flex_none()
                        .border_t_1()
                        .border_color(line())
                        .bg(panel())
                        .text_xs()
                        .text_color(muted())
                        .child(t!("timeline.unscheduled", count = unscheduled).into_owned()),
                )
            })
            .into_any_element()
    }
}
