//! The camera: which part of the world is on screen, and how the reader
//! moves it (pan, cursor-anchored zoom, `fit`, `frame`), and the fly-to
//! between two cameras (`Flight`, after van Wijk and Nuij's "Smooth and
//! efficient zooming and panning"). Pure math, tested natively.

use crate::scene::Rect;

/// Zoom limits, in CSS pixels per world unit.
pub const SCALE_MIN: f32 = 0.2;
pub const SCALE_MAX: f32 = 4.0;
/// `Camera::frame` never zooms in past this, so two close nodes aren't blown up.
pub const FRAME_SCALE_MAX: f32 = 1.5;
/// A fly-to lasts between these, in ms: the shortest for a hop, the longest
/// for a flight of `FLY_LONG` or more.
pub const FLY_MS: (f64, f64) = (500.0, 700.0);
/// A fly-to inside the overlay is capped at this, in ms, so it finishes with
/// the content cross-fade.
pub const OVERLAY_FLY_MS: f64 = 400.0;
/// The path length (`Flight::length`) at which a fly-to takes `FLY_MS.1`.
const FLY_LONG: f64 = 2.0;
/// van Wijk and Nuij's ρ: how much zooming out a long pan costs. √2 is
/// their recommendation.
const RHO: f64 = std::f64::consts::SQRT_2;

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

    /// The camera that shows both rectangles with `padding` CSS pixels around
    /// them: [`Camera::fit`] on both, but never zoomed in past `FRAME_SCALE_MAX`.
    pub fn frame(a: Rect, b: Rect, viewport: [f32; 2], padding: f32) -> Camera {
        let fit = Camera::fit(a.union(&b), viewport, padding);
        Camera { scale: fit.scale.min(FRAME_SCALE_MAX), ..fit }
    }
}

/// A smooth flight from one camera to another: the view zooms out while it
/// pans, then zooms back in, along the path van Wijk and Nuij showed to be
/// the most efficient. `at(t)` gives the camera at `t` (0 to 1) of the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    from: Camera,
    to: Camera,
    /// The visible width in world units at each end.
    w0: f64,
    w1: f64,
    /// World distance between the centers.
    d: f64,
    /// `r0` of the paper, and the path length `S`.
    r0: f64,
    length: f64,
}

impl Flight {
    /// `viewport_width` is the canvas width in CSS pixels.
    pub fn new(from: Camera, to: Camera, viewport_width: f32) -> Flight {
        let vw = viewport_width.max(1.0) as f64;
        let (w0, w1) = (vw / from.scale as f64, vw / to.scale as f64);
        let dx = (to.center[0] - from.center[0]) as f64;
        let dy = (to.center[1] - from.center[1]) as f64;
        let d = dx.hypot(dy);
        let (r0, length);
        if d < 1e-3 * w0.min(w1) {
            // Only a zoom: no path to speak of.
            r0 = 0.0;
            length = (w1 / w0).ln().abs() / RHO;
        } else {
            let r2 = RHO * RHO;
            let b0 = (w1 * w1 - w0 * w0 + r2 * r2 * d * d) / (2.0 * w0 * r2 * d);
            let b1 = (w1 * w1 - w0 * w0 - r2 * r2 * d * d) / (2.0 * w1 * r2 * d);
            let r = |b: f64| (-b + (b * b + 1.0).sqrt()).ln();
            r0 = r(b0);
            length = (r(b1) - r0) / RHO;
        }
        Flight { from, to, w0, w1, d, r0, length }
    }

    /// How long the path is, in the paper's units (0 for no move).
    pub fn length(&self) -> f64 {
        self.length
    }

    /// How long the flight should take, in ms: `FLY_MS.0` for a hop, up to
    /// `FLY_MS.1` for a long one.
    pub fn duration_ms(&self) -> f64 {
        FLY_MS.0 + (FLY_MS.1 - FLY_MS.0) * (self.length / FLY_LONG).clamp(0.0, 1.0)
    }

    /// The camera `t` of the way (0 to 1) along the flight, which starts and
    /// ends gently. Exact at both ends; the scale stays within the zoom limits.
    pub fn at(&self, t: f32) -> Camera {
        if t <= 0.0 || self.length <= 0.0 {
            return if t <= 0.0 { self.from } else { self.to };
        }
        if t >= 1.0 {
            return self.to;
        }
        let t = t as f64;
        let s = self.length * t * t * (3.0 - 2.0 * t);
        let (u, w) = if self.d < 1e-3 * self.w0.min(self.w1) {
            // Only a zoom: the width changes by a constant factor per step.
            let sign = if self.w1 >= self.w0 { 1.0 } else { -1.0 };
            (0.0, self.w0 * (sign * RHO * s).exp())
        } else {
            let r2 = RHO * RHO;
            let a = RHO * s + self.r0;
            let u = self.w0 / r2 * (self.r0.cosh() * a.tanh() - self.r0.sinh());
            (u, self.w0 * self.r0.cosh() / a.cosh())
        };
        let k = if self.d > 0.0 { u / self.d } else { 0.0 };
        let vw = self.w0 * self.from.scale as f64;
        Camera {
            center: [
                (self.from.center[0] as f64 + (self.to.center[0] - self.from.center[0]) as f64 * k) as f32,
                (self.from.center[1] as f64 + (self.to.center[1] - self.from.center[1]) as f64 * k) as f32,
            ],
            scale: ((vw / w) as f32).clamp(SCALE_MIN, SCALE_MAX),
        }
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

    #[test]
    fn frame_shows_both_rectangles_and_does_not_zoom_in_too_far() {
        let a = Rect::from_center([0.0, 0.0], [152.0, 48.0]);
        let b = Rect::from_center([1000.0, 300.0], [152.0, 48.0]);
        let cam = Camera::frame(a, b, VP, 80.0);
        for p in [a.min, a.max, b.min, b.max] {
            let s = cam.world_to_screen(p, VP);
            assert!(s[0] >= 80.0 - 1e-2 && s[0] <= 720.0 + 1e-2 && s[1] >= 80.0 - 1e-2 && s[1] <= 520.0 + 1e-2, "{s:?}");
        }
        assert!(close(cam.center, [500.0, 150.0]));
        // Two overlapping boxes would fill the screen: capped.
        assert_eq!(Camera::frame(a, a, VP, 80.0).scale, FRAME_SCALE_MAX);
    }

    fn flight(from: Camera, to: Camera) -> Flight {
        Flight::new(from, to, VP[0])
    }

    #[test]
    fn a_flight_starts_and_ends_on_its_cameras() {
        let from = Camera { center: [0.0, 0.0], scale: 1.0 };
        let to = Camera { center: [5000.0, -2000.0], scale: 2.0 };
        let f = flight(from, to);
        assert_eq!(f.at(0.0), from);
        assert_eq!(f.at(1.0), to);
        assert_eq!(f.at(-1.0), from);
        assert_eq!(f.at(3.0), to);
        // Just inside the ends it is already close to them.
        let near_end = f.at(0.999);
        assert!((near_end.center[0] - 5000.0).abs() < 5.0 && (near_end.scale - 2.0).abs() < 0.05, "{near_end:?}");
    }

    #[test]
    fn a_long_pan_zooms_out_on_the_way_and_the_center_only_moves_forward() {
        let from = Camera { center: [0.0, 0.0], scale: 2.0 };
        let to = Camera { center: [8000.0, 0.0], scale: 2.0 };
        let f = flight(from, to);
        let mut last = f.at(0.0).center[0];
        let mut lowest = f32::MAX;
        for i in 1..=100 {
            let c = f.at(i as f32 / 100.0);
            assert!(c.center[0] >= last - 1e-2, "went back at {i}");
            assert!(c.center[1].abs() < 1e-2);
            last = c.center[0];
            lowest = lowest.min(c.scale);
        }
        assert!((last - 8000.0).abs() < 1e-2);
        assert!(lowest < 1.0, "it zoomed out to {lowest}");
        // Halfway through the flight is halfway along the path, by symmetry.
        assert!((f.at(0.5).center[0] - 4000.0).abs() < 1.0);
    }

    #[test]
    fn a_short_pan_barely_zooms() {
        let from = Camera { center: [0.0, 0.0], scale: 1.0 };
        let to = Camera { center: [100.0, 40.0], scale: 1.0 };
        let f = flight(from, to);
        for i in 0..=20 {
            assert!(f.at(i as f32 / 20.0).scale > 0.7);
        }
        assert!(f.duration_ms() >= FLY_MS.0 && f.duration_ms() < FLY_MS.0 + 60.0, "{}", f.duration_ms());
    }

    #[test]
    fn a_zoom_in_place_changes_the_scale_by_a_constant_factor_per_step() {
        let from = Camera { center: [10.0, 10.0], scale: 0.5 };
        let to = Camera { center: [10.0, 10.0], scale: 2.0 };
        let f = flight(from, to);
        assert_eq!(f.at(0.5).center, [10.0, 10.0]);
        // The smoothstep puts t = 0.5 halfway through the path: the geometric mean.
        assert!((f.at(0.5).scale - 1.0).abs() < 1e-4, "{}", f.at(0.5).scale);
        let out = flight(to, from);
        assert!((out.at(0.5).scale - 1.0).abs() < 1e-4);
    }

    #[test]
    fn no_move_is_no_flight() {
        let cam = Camera { center: [3.0, 4.0], scale: 1.0 };
        let f = flight(cam, cam);
        assert_eq!(f.length(), 0.0);
        assert_eq!(f.at(0.5), cam);
        assert_eq!(f.duration_ms(), FLY_MS.0);
    }

    #[test]
    fn longer_flights_take_longer_up_to_the_limit() {
        let from = Camera { center: [0.0, 0.0], scale: 1.0 };
        let at = |x: f32| flight(from, Camera { center: [x, 0.0], scale: 1.0 }).duration_ms();
        assert!(at(100.0) < at(2000.0) && at(2000.0) < at(50_000.0) + 1e-9);
        assert!((at(1_000_000.0) - FLY_MS.1).abs() < 1e-6);
        assert!(OVERLAY_FLY_MS < FLY_MS.0);
    }

    #[test]
    fn the_scale_stays_within_the_limits_even_on_a_huge_flight() {
        let from = Camera { center: [0.0, 0.0], scale: SCALE_MAX };
        let to = Camera { center: [1e6, 0.0], scale: SCALE_MAX };
        let f = flight(from, to);
        for i in 0..=50 {
            let c = f.at(i as f32 / 50.0);
            assert!(c.scale >= SCALE_MIN && c.scale <= SCALE_MAX);
        }
    }
}
