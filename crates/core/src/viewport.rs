//! Infinite-canvas camera: pan and zoom maths, independent of any UI toolkit.
//! Screen = map * zoom + pan.

pub const MIN_ZOOM: f32 = 0.1;
pub const MAX_ZOOM: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
        }
    }
}

impl Viewport {
    #[must_use]
    pub fn to_screen(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.zoom + self.pan_x, y * self.zoom + self.pan_y)
    }

    #[must_use]
    pub fn to_map(&self, sx: f32, sy: f32) -> (f32, f32) {
        ((sx - self.pan_x) / self.zoom, (sy - self.pan_y) / self.zoom)
    }

    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        self.pan_x += dx;
        self.pan_y += dy;
    }

    /// Multiplies the zoom by `factor` (clamped) keeping the map point under `(sx, sy)` fixed.
    pub fn zoom_at(&mut self, factor: f32, sx: f32, sy: f32) {
        let (mx, my) = self.to_map(sx, sy);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.pan_x = sx - mx * self.zoom;
        self.pan_y = sy - my * self.zoom;
    }

    /// Fits a `w` x `h` map-space box inside a `view_w` x `view_h` screen, centred.
    pub fn fit(&mut self, w: f32, h: f32, view_w: f32, view_h: f32) {
        if w <= 0.0 || h <= 0.0 || view_w <= 0.0 || view_h <= 0.0 {
            return;
        }
        self.zoom = (view_w / w).min(view_h / h).clamp(MIN_ZOOM, 1.5);
        self.pan_x = (view_w - w * self.zoom) / 2.0;
        self.pan_y = (view_h - h * self.zoom) / 2.0;
    }

    /// Map-space rectangle `(x0, y0, x1, y1)` currently on screen, for culling.
    #[must_use]
    pub fn visible_rect(&self, view_w: f32, view_h: f32) -> (f32, f32, f32, f32) {
        let (x0, y0) = self.to_map(0.0, 0.0);
        let (x1, y1) = self.to_map(view_w, view_h);
        (x0, y0, x1, y1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zoom_at_keeps_the_point_under_the_cursor_fixed() {
        let mut v = Viewport {
            zoom: 1.3,
            pan_x: 40.0,
            pan_y: -25.0,
        };
        let before = v.to_map(300.0, 200.0);
        v.zoom_at(1.7, 300.0, 200.0);
        let after = v.to_map(300.0, 200.0);
        assert!((before.0 - after.0).abs() < 1e-3 && (before.1 - after.1).abs() < 1e-3);
    }

    #[test]
    fn test_zoom_is_clamped() {
        let mut v = Viewport::default();
        v.zoom_at(1000.0, 0.0, 0.0);
        assert!((v.zoom - MAX_ZOOM).abs() < f32::EPSILON);
        v.zoom_at(0.0001, 0.0, 0.0);
        assert!((v.zoom - MIN_ZOOM).abs() < f32::EPSILON);
    }

    #[test]
    fn test_fit_centres_the_content_inside_the_view() {
        let mut v = Viewport::default();
        v.fit(2000.0, 500.0, 1000.0, 800.0);
        let (x0, y0) = v.to_screen(0.0, 0.0);
        let (x1, y1) = v.to_screen(2000.0, 500.0);
        assert!(x0 >= -0.01 && x1 <= 1000.01 && y0 >= -0.01 && y1 <= 800.01);
        assert!(
            (f32::midpoint(x0, x1) - 500.0).abs() < 0.1
                && (f32::midpoint(y0, y1) - 400.0).abs() < 0.1
        );
    }

    #[test]
    fn test_round_trip_screen_and_map() {
        let v = Viewport {
            zoom: 0.7,
            pan_x: 12.0,
            pan_y: 99.0,
        };
        let (sx, sy) = v.to_screen(123.0, 456.0);
        let (mx, my) = v.to_map(sx, sy);
        assert!((mx - 123.0).abs() < 1e-3 && (my - 456.0).abs() < 1e-3);
    }
}
