//! The geometry of "diving into the node", as a pure function of how far
//! along the transition is (`p`, 0 closed to 1 open). `overlay.rs` calls
//! [`pose`] every frame, forwards or backwards, and applies the result to the
//! camera and the panel. See `docs/features/viewer.md`.

use cg_renderer::{Camera, Rect, SCALE_MAX};

/// The camera zooms to at least this scale when a node opens.
pub const DIVE_SCALE: f32 = 2.0;
/// How long opening or closing takes, in ms.
pub const DURATION_MS: f64 = 450.0;
/// With reduced motion: the crossfade's length, in ms.
pub const REDUCED_DURATION_MS: f64 = 150.0;

/// The camera moves during the first 300 ms of 450.
const CAMERA_END: f32 = 300.0 / 450.0;
/// The panel grows from the node's rectangle during the last 270 ms…
const PANEL_START: f32 = 180.0 / 450.0;
/// …and appears over the node a little before that.
const PANEL_SHOW: f32 = 0.25;
/// The content fades in once the panel has nearly arrived.
const CONTENT_START: f32 = 0.7;
/// The plain background fades in over the map between these.
const BACKDROP: (f32, f32) = (0.2, 0.9);
/// The panel's corner radius on screen, in CSS pixels.
pub const PANEL_RADIUS_PX: f32 = 8.0;
/// The panel's final color, matching `--paper` in `style.css`.
pub const PAPER: [u8; 3] = [0xff, 0xfd, 0xf9];

/// A rectangle in CSS pixels from the viewport's top-left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// What `pose` needs besides `p`.
#[derive(Clone, Copy, Debug)]
pub struct Dive {
    /// The camera the reader had before opening, and the one that centers the node.
    pub from: Camera,
    pub to: Camera,
    pub viewport: [f32; 2],
    /// The node's box now, in world units.
    pub node: Rect,
    /// Where the panel ends up (laid out, without the transform).
    pub panel: ScreenRect,
    /// Reduced motion: the camera stays and everything crossfades.
    pub reduced: bool,
}

/// How the panel, laid out at its final rectangle, is moved onto an earlier one:
/// `translate(dx, dy) scale(sx, sy)` from its top-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelTransform {
    pub dx: f32,
    pub dy: f32,
    pub sx: f32,
    pub sy: f32,
}

/// Everything that changes during the transition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub camera: Camera,
    pub panel: PanelTransform,
    pub panel_opacity: f32,
    /// 0: the node's color; 1: the paper color.
    pub fill: f32,
    pub content_opacity: f32,
    /// The plain background over the map.
    pub backdrop_opacity: f32,
}

/// The camera that centers a node at `max(current scale, DIVE_SCALE)`, never
/// past `SCALE_MAX`.
pub fn dive_camera(current: Camera, node_center: [f32; 2]) -> Camera {
    Camera { center: node_center, scale: current.scale.max(DIVE_SCALE).min(SCALE_MAX) }
}

/// The opacity of the panel's content `t` (0 to 1) of the way through a hop
/// to another node: it fades out to nothing at 0.5, where the content is
/// swapped, and back in.
pub fn hop_opacity(t: f32) -> f32 {
    (1.0 - 2.0 * t.clamp(0.0, 1.0)).abs()
}

/// The state at progress `p`.
pub fn pose(d: &Dive, p: f32) -> Pose {
    let p = p.clamp(0.0, 1.0);
    if d.reduced {
        let fade = p;
        return Pose {
            camera: d.from,
            panel: PanelTransform { dx: 0.0, dy: 0.0, sx: 1.0, sy: 1.0 },
            panel_opacity: fade,
            fill: 1.0,
            content_opacity: fade,
            backdrop_opacity: fade,
        };
    }
    let camera = camera_at(d.from, d.to, ease_in_out_cubic(span(p, 0.0, CAMERA_END)));
    let lo = camera.world_to_screen(d.node.min, d.viewport);
    let hi = camera.world_to_screen(d.node.max, d.viewport);
    let node = ScreenRect { x: lo[0], y: lo[1], w: hi[0] - lo[0], h: hi[1] - lo[1] };
    let grown = ease_out_cubic(span(p, PANEL_START, 1.0));
    Pose {
        camera,
        panel: transform(lerp_rect(node, d.panel, grown), d.panel),
        panel_opacity: span(p, PANEL_SHOW, PANEL_START),
        fill: grown,
        content_opacity: span(p, CONTENT_START, 1.0),
        backdrop_opacity: span(p, BACKDROP.0, BACKDROP.1),
    }
}

/// Between two cameras: the center moves in a straight line, and the scale
/// changes by a constant factor per step, so a zoom looks even.
fn camera_at(from: Camera, to: Camera, t: f32) -> Camera {
    if t <= 0.0 {
        return from;
    }
    if t >= 1.0 {
        return to;
    }
    Camera {
        center: [lerp(from.center[0], to.center[0], t), lerp(from.center[1], to.center[1], t)],
        scale: from.scale * (to.scale / from.scale).powf(t),
    }
}

fn transform(at: ScreenRect, home: ScreenRect) -> PanelTransform {
    PanelTransform {
        dx: at.x - home.x,
        dy: at.y - home.y,
        sx: at.w / home.w.max(1.0),
        sy: at.h / home.h.max(1.0),
    }
}

fn lerp_rect(a: ScreenRect, b: ScreenRect, t: f32) -> ScreenRect {
    ScreenRect { x: lerp(a.x, b.x, t), y: lerp(a.y, b.y, t), w: lerp(a.w, b.w, t), h: lerp(a.h, b.h, t) }
}

/// Exact at both ends, unlike `a + (b - a) * t`.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

/// 0 up to `start`, 1 from `end`, linear between.
fn span(p: f32, start: f32, end: f32) -> f32 {
    ((p - start) / (end - start)).clamp(0.0, 1.0)
}

fn ease_in_out_cubic(t: f32) -> f32 {
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// `#rrggbb` → its channels.
pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let n = u32::from_str_radix(s.strip_prefix('#')?, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// A CSS color between two: `a` at 0, `b` at 1.
pub fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> String {
    let c = |i: usize| lerp(a[i] as f32, b[i] as f32, t.clamp(0.0, 1.0)).round() as u8;
    format!("rgb({}, {}, {})", c(0), c(1), c(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VP: [f32; 2] = [1280.0, 800.0];

    fn dive(reduced: bool) -> Dive {
        let from = Camera { center: [100.0, 50.0], scale: 0.8 };
        let node = Rect { min: [380.0, 160.0], max: [532.0, 208.0] };
        Dive {
            from,
            to: dive_camera(from, node.center()),
            viewport: VP,
            node,
            panel: ScreenRect { x: 96.0, y: 32.0, w: 1088.0, h: 736.0 },
            reduced,
        }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn the_dive_never_zooms_out_and_stays_within_the_limit() {
        let at = |scale| dive_camera(Camera { center: [0.0, 0.0], scale }, [5.0, 6.0]);
        assert_eq!(at(0.5), Camera { center: [5.0, 6.0], scale: DIVE_SCALE });
        assert_eq!(at(3.0).scale, 3.0);
        assert_eq!(at(SCALE_MAX).scale, SCALE_MAX);
        assert_eq!(at(SCALE_MAX + 1.0).scale, SCALE_MAX);
    }

    #[test]
    fn closed_shows_the_map_as_it_was() {
        let d = dive(false);
        let p = pose(&d, 0.0);
        assert_eq!(p.camera, d.from);
        assert_eq!((p.panel_opacity, p.content_opacity, p.backdrop_opacity), (0.0, 0.0, 0.0));
    }

    #[test]
    fn open_is_the_final_state() {
        let d = dive(false);
        let p = pose(&d, 1.0);
        assert_eq!(p.camera, d.to);
        assert_eq!(p.panel, PanelTransform { dx: 0.0, dy: 0.0, sx: 1.0, sy: 1.0 });
        assert_eq!((p.panel_opacity, p.fill, p.content_opacity, p.backdrop_opacity), (1.0, 1.0, 1.0, 1.0));
        // The node is in the middle of the screen.
        let mid = p.camera.world_to_screen(d.node.center(), VP);
        assert!(near(mid[0], 640.0) && near(mid[1], 400.0));
    }

    #[test]
    fn the_panel_starts_on_the_node_and_follows_it_while_the_camera_moves() {
        let d = dive(false);
        for p in [0.1, 0.25, PANEL_START] {
            let pose = pose(&d, p);
            let lo = pose.camera.world_to_screen(d.node.min, VP);
            let hi = pose.camera.world_to_screen(d.node.max, VP);
            let panel = d.panel;
            // Where the panel is now: its home rectangle moved by the transform.
            let (x, y) = (panel.x + pose.panel.dx, panel.y + pose.panel.dy);
            let (w, h) = (panel.w * pose.panel.sx, panel.h * pose.panel.sy);
            assert!(near(x, lo[0]) && near(y, lo[1]), "p={p}");
            assert!(near(x + w, hi[0]) && near(y + h, hi[1]), "p={p}");
        }
    }

    #[test]
    fn the_zoom_is_even_and_only_goes_in() {
        let d = dive(false);
        let mut last = d.from.scale;
        for i in 0..=100 {
            let scale = pose(&d, i as f32 / 100.0).camera.scale;
            assert!(scale >= last - 1e-6, "scale went back at step {i}");
            last = scale;
        }
        assert!(near(last, 2.0));
        // Halfway through the camera's phase of the log-eased zoom: the geometric mean.
        let mid = pose(&d, CAMERA_END / 2.0).camera.scale;
        assert!(near(mid, (0.8f32 * 2.0).sqrt()), "{mid}");
    }

    #[test]
    fn the_panel_only_grows_and_fades_in() {
        let d = dive(false);
        let mut last = pose(&d, PANEL_START);
        for i in 0..=100 {
            let p = PANEL_START + (1.0 - PANEL_START) * i as f32 / 100.0;
            let now = pose(&d, p);
            assert!(now.panel.sx >= last.panel.sx - 1e-4 && now.panel.sy >= last.panel.sy - 1e-4, "p={p}");
            assert!(now.fill >= last.fill && now.content_opacity >= last.content_opacity);
            assert!(now.backdrop_opacity >= last.backdrop_opacity);
            last = now;
        }
    }

    #[test]
    fn reduced_motion_keeps_the_camera_and_crossfades() {
        let d = dive(true);
        for p in [0.0, 0.3, 0.7, 1.0] {
            let pose = pose(&d, p);
            assert_eq!(pose.camera, d.from);
            assert_eq!(pose.panel, PanelTransform { dx: 0.0, dy: 0.0, sx: 1.0, sy: 1.0 });
            assert_eq!(pose.panel_opacity, p);
            assert_eq!(pose.backdrop_opacity, p);
        }
    }

    #[test]
    fn a_hop_fades_the_content_out_and_in() {
        assert_eq!(hop_opacity(0.0), 1.0);
        assert_eq!(hop_opacity(0.5), 0.0);
        assert_eq!(hop_opacity(1.0), 1.0);
        assert!((hop_opacity(0.25) - 0.5).abs() < 1e-6 && (hop_opacity(0.75) - 0.5).abs() < 1e-6);
        // Retargeting in the second half, as `overlay.rs` does (t becomes 1 - t), keeps the opacity.
        for t in [0.55, 0.7, 0.95] {
            assert!((hop_opacity(1.0 - t) - hop_opacity(t)).abs() < 1e-6);
        }
        assert_eq!((hop_opacity(-1.0), hop_opacity(2.0)), (1.0, 1.0));
    }

    #[test]
    fn progress_is_clamped() {
        // Closing is this function at a falling p, so it needs nothing else.
        let d = dive(false);
        assert_eq!(pose(&d, -1.0), pose(&d, 0.0));
        assert_eq!(pose(&d, 2.0), pose(&d, 1.0));
    }

    #[test]
    fn colors() {
        assert_eq!(parse_hex("#b03a2e"), Some([0xb0, 0x3a, 0x2e]));
        assert_eq!(parse_hex("b03a2e"), None);
        assert_eq!(mix([0, 0, 0], [255, 255, 255], 0.0), "rgb(0, 0, 0)");
        assert_eq!(mix([0, 0, 0], [255, 255, 255], 1.0), "rgb(255, 255, 255)");
        assert_eq!(mix([0, 100, 200], [100, 200, 0], 0.5), "rgb(50, 150, 100)");
    }
}
