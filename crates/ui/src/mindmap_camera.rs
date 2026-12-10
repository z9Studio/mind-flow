//! Pan / zoom / fit handlers for the infinite canvas.

use app_core::TopicId;
use gpui::{Context, MouseMoveEvent, PinchEvent, Pixels, Point, ScrollEvent, Window, px};

use crate::mindmap_view::{Drag, MindMapView};

/// Margin kept around a topic when it is scrolled back into view.
const REVEAL_MARGIN: f32 = 90.0;

impl MindMapView {
    /// Size of the canvas in pixels; falls back to the window until the first paint is known.
    pub(crate) fn view_size(&self, window: &Window) -> (f32, f32) {
        let b = self.canvas_bounds.get();
        if b.size.width > px(1.0) {
            (f32::from(b.size.width), f32::from(b.size.height))
        } else {
            let s = window.viewport_size();
            (f32::from(s.width), f32::from(s.height))
        }
    }

    /// Window position -> canvas-local position.
    pub(crate) fn local(&self, p: Point<Pixels>) -> (f32, f32) {
        let o = self.canvas_bounds.get().origin;
        (f32::from(p.x - o.x), f32::from(p.y - o.y))
    }

    pub(crate) fn zoom_by(&mut self, factor: f32, window: &Window, cx: &mut Context<'_, Self>) {
        let (w, h) = self.view_size(window);
        self.vp.zoom_at(factor, w / 2.0, h / 2.0);
        cx.notify();
    }

    pub(crate) fn fit(&mut self, cx: &mut Context<'_, Self>) {
        self.fit_pending = true;
        cx.notify();
    }

    /// Centres the camera on a topic (used by search / palette jumps).
    pub(crate) fn center_on(&mut self, id: TopicId, window: &Window, cx: &mut Context<'_, Self>) {
        if let Some(n) = self.node_box(id) {
            let (w, h) = self.view_size(window);
            self.vp.pan_x = w / 2.0 - (n.x + n.w / 2.0) * self.vp.zoom;
            self.vp.pan_y = h / 2.0 - (n.y + n.h / 2.0) * self.vp.zoom;
            cx.notify();
        }
    }

    /// Pans the minimum needed to keep a topic on screen (keyboard navigation, new topics).
    pub(crate) fn reveal(&mut self, id: TopicId, cx: &mut Context<'_, Self>) {
        let b = self.canvas_bounds.get();
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let Some(n) = self.node_box(id) else { return };
        if w < 1.0 {
            return;
        }
        let z = self.vp.zoom;
        let (x0, y0) = self.vp.to_screen(n.x, n.y);
        let (x1, y1) = (x0 + n.w * z, y0 + n.h * z);
        let shift = |lo: f32, hi: f32, size: f32| {
            if lo < REVEAL_MARGIN {
                REVEAL_MARGIN - lo
            } else if hi > size - REVEAL_MARGIN {
                size - REVEAL_MARGIN - hi
            } else {
                0.0
            }
        };
        let (dx, dy) = (shift(x0, x1, w), shift(y0, y1, h));
        if dx != 0.0 || dy != 0.0 {
            self.vp.pan_by(dx, dy);
            cx.notify();
        }
    }

    /// Trackpad / wheel: scroll pans, Cmd/Ctrl + scroll zooms around the cursor.
    pub(crate) fn on_scroll(&mut self, e: &ScrollEvent, cx: &mut Context<'_, Self>) {
        let d = e.delta.pixel_delta(px(18.0));
        let (dx, dy) = (f32::from(d.x), f32::from(d.y));
        if e.modifiers.platform || e.modifiers.control {
            let (sx, sy) = self.local(e.position);
            self.vp.zoom_at((dy * 0.01).exp(), sx, sy);
        } else {
            self.vp.pan_by(dx, dy);
        }
        cx.notify();
    }

    pub(crate) fn on_pinch(&mut self, e: &PinchEvent, cx: &mut Context<'_, Self>) {
        let (sx, sy) = self.local(e.position);
        self.vp.zoom_at(1.0 + e.delta, sx, sy);
        cx.notify();
    }

    pub(crate) fn drag_start(&mut self, p: Point<Pixels>) {
        self.drag = Some(Drag {
            from: self.local(p),
            pan: (self.vp.pan_x, self.vp.pan_y),
        });
    }

    pub(crate) fn drag_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<'_, Self>) {
        let Some(d) = self.drag else { return };
        if e.pressed_button != Some(gpui::MouseButton::Left) {
            self.drag = None;
            return;
        }
        let (x, y) = self.local(e.position);
        self.vp.pan_x = d.pan.0 + x - d.from.0;
        self.vp.pan_y = d.pan.1 + y - d.from.1;
        cx.notify();
    }
}
