//! The camera: which part of the world is on screen, and how the reader
//! moves it (pan, cursor-anchored zoom, `fit`). Pure math, tested natively.
//! `frame()` and fly-to arrive with navigation (M5).

use crate::scene::Rect;

/// Zoom limits, in CSS pixels per world unit.
pub const SCALE_MIN: f32 = 0.2;
pub const SCALE_MAX: f32 = 4.0;

/// `center` is the world point at the middle of the canvas. `scale` is CSS
/// pixels per world unit. World y points down, like screen y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub center: [f32; 2],
    pub scale: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self { center: [0.0, 0.0], scale: 1.0 }
    }
}

impl Camera {
    /// Maps a world point to CSS pixels from the canvas's top-left corner.
    /// `viewport` is the canvas size in CSS pixels. The shaders do the same math.
    pub fn world_to_screen(&self, p: [f32; 2], viewport: [f32; 2]) -> [f32; 2] {
        [
            (p[0] - self.center[0]) * self.scale + viewport[0] * 0.5,
            (p[1] - self.center[1]) * self.scale + viewport[1] * 0.5,
        ]
    }

    /// The inverse of [`Camera::world_to_screen`].
    pub fn screen_to_world(&self, p: [f32; 2], viewport: [f32; 2]) -> [f32; 2] {
        [
            (p[0] - viewport[0] * 0.5) / self.scale + self.center[0],
            (p[1] - viewport[1] * 0.5) / self.scale + self.center[1],
        ]
    }

    /// The world rectangle on screen.
    pub fn visible(&self, viewport: [f32; 2]) -> Rect {
        Rect { min: self.screen_to_world([0.0, 0.0], viewport), max: self.screen_to_world(viewport, viewport) }
    }

    /// Moves the view with the pointer: `delta` is the pointer movement in CSS pixels.
    pub fn pan_by(&mut self, delta: [f32; 2]) {
        self.center[0] -= delta[0] / self.scale;
        self.center[1] -= delta[1] / self.scale;
    }

    /// Multiplies the scale by `factor` (clamped to `SCALE_MIN`–`SCALE_MAX`),
    /// keeping the world point under `anchor` (CSS pixels) where it is.
    pub fn zoom_at(&mut self, anchor: [f32; 2], factor: f32, viewport: [f32; 2]) {
        let before = self.screen_to_world(anchor, viewport);
        self.scale = (self.scale * factor).clamp(SCALE_MIN, SCALE_MAX);
        let after = self.screen_to_world(anchor, viewport);
        self.center[0] += before[0] - after[0];
        self.center[1] += before[1] - after[1];
    }

    /// Keeps the scale within its limits and the center within `bounds`, so
    /// some of the graph is always on screen.
    pub fn clamp_to(&mut self, bounds: Rect) {
        self.scale = self.scale.clamp(SCALE_MIN, SCALE_MAX);
        for axis in 0..2 {
            self.center[axis] = self.center[axis].clamp(bounds.min[axis], bounds.max[axis]);
        }
    }

    /// The camera that shows all of `bounds` with `padding` CSS pixels around
    /// it, as large as the zoom limits allow, centered on it.
    pub fn fit(bounds: Rect, viewport: [f32; 2], padding: f32) -> Camera {
        let size = bounds.size();
        let room = [(viewport[0] - 2.0 * padding).max(1.0), (viewport[1] - 2.0 * padding).max(1.0)];
        let scale = (room[0] / size[0].max(1.0)).min(room[1] / size[1].max(1.0));
        Camera { center: bounds.center(), scale: scale.clamp(SCALE_MIN, SCALE_MAX) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VP: [f32; 2] = [800.0, 600.0];

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }

    #[test]
    fn center_maps_to_middle_of_viewport() {
        let cam = Camera { center: [100.0, -20.0], scale: 2.0 };
        assert_eq!(cam.world_to_screen([100.0, -20.0], VP), [400.0, 300.0]);
        assert_eq!(cam.world_to_screen([110.0, -20.0], VP), [420.0, 300.0]);
    }

    #[test]
    fn world_screen_round_trip() {
        let cam = Camera { center: [37.5, -812.0], scale: 0.37 };
        for p in [[0.0, 0.0], [1234.5, -99.0], [-5000.0, 3000.0]] {
            assert!(close(cam.screen_to_world(cam.world_to_screen(p, VP), VP), p));
        }
        let v = cam.visible(VP);
        assert!(close(v.center(), cam.center));
        assert!((v.size()[0] - 800.0 / 0.37).abs() < 1e-2);
    }

    #[test]
    fn pan_follows_the_pointer() {
        let mut cam = Camera { center: [0.0, 0.0], scale: 2.0 };
        let p = [10.0, 20.0];
        let before = cam.world_to_screen(p, VP);
        cam.pan_by([30.0, -40.0]);
        let after = cam.world_to_screen(p, VP);
        assert!(close(after, [before[0] + 30.0, before[1] - 40.0]));
    }

    #[test]
    fn zoom_keeps_the_point_under_the_cursor() {
        let mut cam = Camera { center: [50.0, 50.0], scale: 1.0 };
        let cursor = [123.0, 456.0];
        let world = cam.screen_to_world(cursor, VP);
        cam.zoom_at(cursor, 1.7, VP);
        assert!((cam.scale - 1.7).abs() < 1e-6);
        assert!(close(cam.world_to_screen(world, VP), cursor));
        // Clamped at the limits, still anchored.
        cam.zoom_at(cursor, 100.0, VP);
        assert_eq!(cam.scale, SCALE_MAX);
        assert!(close(cam.world_to_screen(world, VP), cursor));
        cam.zoom_at(cursor, 0.0001, VP);
        assert_eq!(cam.scale, SCALE_MIN);
    }

    #[test]
    fn clamp_keeps_the_center_on_the_graph() {
        let bounds = Rect { min: [0.0, 0.0], max: [100.0, 50.0] };
        let mut cam = Camera { center: [-500.0, 20.0], scale: 9.0 };
        cam.clamp_to(bounds);
        assert_eq!(cam, Camera { center: [0.0, 20.0], scale: SCALE_MAX });
    }

    #[test]
    fn fit_frames_the_bounds() {
        let bounds = Rect { min: [-100.0, -50.0], max: [300.0, 150.0] };
        let cam = Camera::fit(bounds, VP, 50.0);
        // 700 px across 400 units, 500 px across 200 units: width limits.
        assert!((cam.scale - 1.75).abs() < 1e-6);
        assert_eq!(cam.center, [100.0, 50.0]);
        let tl = cam.world_to_screen(bounds.min, VP);
        assert!((tl[0] - 50.0).abs() < 1e-3 && tl[1] >= 50.0);
        // A huge graph is limited by SCALE_MIN.
        let huge = Rect { min: [0.0, 0.0], max: [1e6, 10.0] };
        assert_eq!(Camera::fit(huge, VP, 50.0).scale, SCALE_MIN);
    }
}
