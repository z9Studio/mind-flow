//! Presentation mode: every top-level branch is a slide; the camera flies to it.

use std::collections::HashSet;

use app_core::TopicId;
use gpui::component::{Icon, IconName, Sizable as _};
use gpui::prelude::*;
use gpui::{Context, Window, div, px};
use rust_i18n::t;

use crate::mindmap_controls::glass;
use crate::mindmap_view::{MindMapView, ViewMode};
use crate::studio::{ACCENT, hex, line, muted, panel, text};

impl MindMapView {
    /// One slide per top-level branch; a map with no branches is a single slide.
    pub(crate) fn slides(&self) -> Vec<TopicId> {
        let map = self.editor.map();
        match map.get(map.root()) {
            Some(t) if !t.children.is_empty() => t.children.clone(),
            _ => vec![map.root()],
        }
    }

    pub fn start_present(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.mode = ViewMode::Present;
        self.go_slide(0, window, cx);
    }

    /// Selects slide `i` and frames its visible subtree.
    pub(crate) fn go_slide(&mut self, i: usize, window: &Window, cx: &mut Context<'_, Self>) {
        let slides = self.slides();
        let Some(&id) = slides.get(i.min(slides.len().saturating_sub(1))) else {
            return;
        };
        self.slide = i.min(slides.len() - 1);
        self.editor.select(id);
        self.layout();
        let mut set = HashSet::new();
        let mut stack = vec![id];
        while let Some(t) = stack.pop() {
            set.insert(t);
            if let Some(topic) = self.editor.map().get(t).filter(|t| !t.collapsed) {
                stack.extend(topic.children.iter().copied());
            }
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &t in &set {
            if let Some(n) = self.node_box(t) {
                x0 = x0.min(n.x);
                y0 = y0.min(n.y);
                x1 = x1.max(n.x + n.w);
                y1 = y1.max(n.y + n.h);
            }
        }
        if x1 > x0 {
            let (w, h) = self.view_size(window);
            // Leave room for the slide bar on top and the filmstrip at the bottom.
            let zoom = ((w * 0.78) / (x1 - x0))
                .min((h * 0.55) / (y1 - y0))
                .clamp(0.1, 1.6);
            self.vp.zoom = zoom;
            self.vp.pan_x = w / 2.0 - f32::midpoint(x0, x1) * zoom;
            self.vp.pan_y = h * 0.46 - f32::midpoint(y0, y1) * zoom;
        }
        self.present_set = set;
        cx.notify();
    }

    pub(crate) fn present_bar(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let slides = self.slides();
        let title = slides
            .get(self.slide)
            .and_then(|&id| self.editor.map().get(id))
            .map_or_else(String::new, |t| t.title.clone());
        let step = |id: &'static str, label: String, delta: isize| {
            div()
                .id(id)
                .px_3()
                .py_1()
                .rounded_lg()
                .cursor_pointer()
                .text_sm()
                .text_color(text())
                .hover(|s| s.bg(hex(ACCENT).opacity(0.25)))
                .child(label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let next = this.slide.saturating_add_signed(delta);
                    this.go_slide(next, window, cx);
                }))
        };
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
                    .gap_3()
                    .p_1()
                    .child(step("pr-prev", format!("◀ {}", t!("studio.prev")), -1))
                    .child(div().text_sm().text_color(text()).child(format!(
                        "{} — {title}",
                        t!("studio.slide", n = self.slide + 1, total = slides.len())
                    )))
                    .child(step("pr-next", format!("{} ▶", t!("studio.next")), 1))
                    .child(
                        div()
                            .id("pr-exit")
                            .px_3()
                            .py_1()
                            .rounded_lg()
                            .cursor_pointer()
                            .text_sm()
                            .text_color(muted())
                            .hover(|s| s.bg(hex(0x00ef_5350).opacity(0.25)))
                            .child(t!("studio.exit_present").into_owned())
                            .on_click(
                                cx.listener(|this, _, _, cx| this.set_mode(ViewMode::Canvas, cx)),
                            ),
                    ),
            )
    }

    pub(crate) fn filmstrip(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let cards: Vec<_> = self
            .slides()
            .into_iter()
            .enumerate()
            .filter_map(|(i, id)| {
                let t = self.editor.map().get(id)?;
                let on = i == self.slide;
                Some(
                    div()
                        .id(("slide", i))
                        .w(px(190.0))
                        .flex_none()
                        .p_3()
                        .rounded_xl()
                        .cursor_pointer()
                        .border_1()
                        .border_color(if on { hex(ACCENT) } else { line() })
                        .bg(if on {
                            hex(ACCENT).opacity(0.16)
                        } else {
                            panel()
                        })
                        .text_color(text())
                        .text_sm()
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted())
                                .child(format!("{}", i + 1)),
                        )
                        .child(div().truncate().child(t.title.clone()))
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.go_slide(i, window, cx)),
                        ),
                )
            })
            .collect();
        div()
            .id("filmstrip")
            .absolute()
            .bottom(px(0.0))
            .left_0()
            .right_0()
            .flex()
            .gap_3()
            .p_3()
            .overflow_x_scroll()
            .bg(panel().opacity(0.92))
            .border_t_1()
            .border_color(line())
            .children(cards)
    }

    /// Presenter notes of the current slide, in place of the inspector.
    pub(crate) fn notes_panel(&self) -> impl IntoElement {
        let note = self
            .editor
            .map()
            .get(self.editor.selected())
            .map_or_default(|t| t.note.clone());
        let body = if note.trim().is_empty() {
            t!("studio.no_notes").into_owned()
        } else {
            note
        };
        div()
            .w(px(300.0))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(panel())
            .border_l_1()
            .border_color(line())
            .text_color(text())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .child(Icon::new(IconName::File).small())
                    .child(t!("studio.notes_title").into_owned()),
            )
            .child(div().text_sm().text_color(muted()).child(body))
    }
}
