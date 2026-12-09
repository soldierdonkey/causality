//! Edges: each is a quadratic Bézier from the cause's box to the effect's,
//! bent to one side so A→B and B→A don't overlap, trimmed at both box
//! borders, sampled into a polyline (`EdgePath`, also used by picking), and
//! tessellated into a triangle strip with an arrowhead at the effect.
//! Widths are in CSS pixels and applied in `shaders/edges.wgsl`, so the
//! geometry is rebuilt only when the scene changes, never on zoom.

use bytemuck::{Pod, Zeroable};

use crate::nodes;
use crate::scene::{Emphasis, NodeKind, Rect, Scene, SceneEdge, SceneNode, Strength};

/// How far the curve bends: the control point's distance from the straight
/// line, as a fraction of the distance between the box centers.
pub const EDGE_BEND: f32 = 0.15;
/// The bend never exceeds this many world units.
const EDGE_BEND_MAX: f32 = 120.0;
/// Samples along a curve: one per this many world units, within the limits.
const SAMPLE_SPACING: f32 = 20.0;
const SAMPLES_MIN: usize = 8;
const SAMPLES_MAX: usize = 32;
/// The arrowhead's tip stops this far outside the effect's border, in world units.
const TIP_GAP: f32 = 2.0;
/// Edge color: a neutral dark grey, and darker when lit by hovering.
const EDGE_COLOR: [f32; 4] = [0.29, 0.31, 0.34, 0.7];
const EDGE_COLOR_LIT: [f32; 4] = [0.16, 0.17, 0.2, 0.95];
/// Lit edges are this much wider.
const LIT_WIDTH: f32 = 1.4;

/// Line width and arrowhead length and half-width, in CSS pixels.
fn strength_style(s: Strength) -> (f32, f32, f32) {
    match s {
        Strength::Weak => (1.25, 8.0, 3.5),
        Strength::Moderate => (1.75, 10.0, 4.5),
        Strength::Strong => (3.0, 13.0, 6.0),
    }
}

/// An edge's visible curve, sampled.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgePath {
    /// From the cause's border to the arrowhead's tip, in world units.
    pub points: Vec<[f32; 2]>,
    /// Unit normal of the curve at each point.
    pub normals: Vec<[f32; 2]>,
    /// Distance along the curve from the first point, in world units.
    pub arc: Vec<f32>,
}

impl EdgePath {
    pub fn tip(&self) -> [f32; 2] {
        *self.points.last().expect("an edge path has points")
    }

    /// Unit direction of travel at the tip.
    pub fn tip_dir(&self) -> [f32; 2] {
        let n = *self.normals.last().expect("an edge path has points");
        [n[1], -n[0]]
    }

    pub fn length(&self) -> f32 {
        *self.arc.last().unwrap_or(&0.0)
    }

    /// The point halfway along the curve.
    pub fn midpoint(&self) -> [f32; 2] {
        let half = self.length() * 0.5;
        let i = self.arc.iter().position(|&a| a >= half).unwrap_or(0).max(1).min(self.points.len() - 1);
        let (a0, a1) = (self.arc[i - 1], self.arc[i]);
        let t = if a1 > a0 { (half - a0) / (a1 - a0) } else { 0.0 };
        lerp(self.points[i - 1], self.points[i], t)
    }
}

/// The quadratic Bézier between two box centers, before trimming.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Curve {
    pub p0: [f32; 2],
    pub c: [f32; 2],
    pub p2: [f32; 2],
}

impl Curve {
    /// Bent to the right of the direction of travel (in screen terms, y
    /// down), so the reverse edge bends the other way.
    pub fn between(from: [f32; 2], to: [f32; 2]) -> Curve {
        let d = sub(to, from);
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        let bend = (len * EDGE_BEND).min(EDGE_BEND_MAX);
        let normal = if len > 0.0 { [-d[1] / len, d[0] / len] } else { [0.0, 0.0] };
        let mid = lerp(from, to, 0.5);
        Curve { p0: from, c: [mid[0] + normal[0] * bend, mid[1] + normal[1] * bend], p2: to }
    }

    pub fn at(&self, t: f32) -> [f32; 2] {
        let u = 1.0 - t;
        std::array::from_fn(|i| u * u * self.p0[i] + 2.0 * u * t * self.c[i] + t * t * self.p2[i])
    }

    pub fn tangent(&self, t: f32) -> [f32; 2] {
        std::array::from_fn(|i| 2.0 * (1.0 - t) * (self.c[i] - self.p0[i]) + 2.0 * t * (self.p2[i] - self.c[i]))
    }
}

/// The visible part of the edge from `from` to `to`: from where the curve
/// leaves the cause's box to just outside the effect's box. `None` if the
/// boxes overlap so much that nothing is visible.
pub fn edge_path(from: &SceneNode, to: &SceneNode) -> Option<EdgePath> {
    let curve = Curve::between(from.center, to.center);
    let src = from.rect();
    let dst = grow(to.rect(), TIP_GAP);
    // Coarse scan for where the curve leaves `src` and enters `dst`.
    const SCAN: usize = 64;
    let inside = |r: &Rect, t: f32| r.contains(curve.at(t));
    let exit = (0..=SCAN).map(|i| i as f32 / SCAN as f32).find(|&t| !inside(&src, t))?;
    let entry = (0..=SCAN).map(|i| i as f32 / SCAN as f32).rev().find(|&t| !inside(&dst, t))?;
    if entry <= exit {
        return None;
    }
    // Refine both crossings by bisection.
    let t0 = bisect(|t| inside(&src, t), (exit - 1.0 / SCAN as f32).max(0.0), exit);
    let t1 = bisect(|t| !inside(&dst, t), entry, (entry + 1.0 / SCAN as f32).min(1.0));

    let chord = dist(curve.at(t0), curve.at(t1));
    let n = ((chord / SAMPLE_SPACING) as usize).clamp(SAMPLES_MIN, SAMPLES_MAX);
    let mut points = Vec::with_capacity(n + 1);
    let mut normals = Vec::with_capacity(n + 1);
    let mut arc = Vec::with_capacity(n + 1);
    let mut along = 0.0;
    for i in 0..=n {
        let t = t0 + (t1 - t0) * i as f32 / n as f32;
        let p = curve.at(t);
        let d = curve.tangent(t);
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
        if let Some(&q) = points.last() {
            along += dist(q, p);
        }
        arc.push(along);
        points.push(p);
        normals.push([-d[1] / len, d[0] / len]);
    }
    Some(EdgePath { points, normals, arc })
}

/// The last `t` in `[a, b]` for which `first` holds, if it holds at `a`
/// and not at `b`.
fn bisect(first: impl Fn(f32) -> bool, mut a: f32, mut b: f32) -> f32 {
    for _ in 0..20 {
        let m = (a + b) * 0.5;
        if first(m) { a = m } else { b = m }
    }
    b
}

fn grow(r: Rect, by: f32) -> Rect {
    Rect { min: [r.min[0] - by, r.min[1] - by], max: [r.max[0] + by, r.max[1] + by] }
}

fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn lerp(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

pub(crate) fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    let d = sub(a, b);
    (d[0] * d[0] + d[1] * d[1]).sqrt()
}

/// Every edge's path, in `Scene::edges` order (`None` where nothing is visible).
pub fn edge_paths(scene: &Scene) -> Vec<Option<EdgePath>> {
    scene
        .edges
        .iter()
        .map(|e| match (scene.nodes.get(e.source), scene.nodes.get(e.target)) {
            (Some(a), Some(b)) => edge_path(a, b),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Tessellation

/// One vertex of an edge strip or arrowhead. Must match `EdgeVertex::ATTRIBUTES`
/// and `edges.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct EdgeVertex {
    /// A point on the curve (or the arrowhead's tip), in world units.
    pub pos: [f32; 2],
    /// Strip: the unit normal. Arrowhead: the offset from the tip in CSS pixels.
    pub offset: [f32; 2],
    /// Non-premultiplied sRGB.
    pub color: [f32; 4],
    /// Strip: side (−1 or 1), half width (CSS px), arc length and arc length
    /// left to the tip (world units). Arrowhead: barycentric coordinates.
    pub line: [f32; 4],
    /// x: dashed; y: touches a minor node (thins out with level of detail);
    /// z: 1 for arrowhead vertices; w: arrowhead length (CSS px).
    pub style: [f32; 4],
}

impl EdgeVertex {
    pub(crate) const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
        0 => Float32x2, // pos
        1 => Float32x2, // offset
        2 => Float32x4, // color
        3 => Float32x4, // line
        4 => Float32x4, // style
    ];

    pub(crate) fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

/// The color, width and opacity of an edge from its strength, its ends'
/// greying, and hovering.
fn edge_color(scene: &Scene, e: &SceneEdge) -> ([f32; 4], f32) {
    let greyed = e.greyed
        || scene.nodes.get(e.source).is_some_and(|n| n.greyed)
        || scene.nodes.get(e.target).is_some_and(|n| n.greyed);
    let (mut color, mut width) = match e.emphasis {
        Emphasis::Lit | Emphasis::Hovered => (EDGE_COLOR_LIT, LIT_WIDTH),
        _ => (EDGE_COLOR, 1.0),
    };
    if e.emphasis == Emphasis::Dimmed {
        color[3] *= nodes::DIM_OPACITY;
        width = 1.0;
    }
    if greyed {
        color[3] *= nodes::GREY_OPACITY;
    }
    (color, width)
}

/// Triangles for every edge: a strip along its path and an arrowhead at its tip.
pub(crate) fn tessellate(scene: &Scene, paths: &[Option<EdgePath>]) -> Vec<EdgeVertex> {
    let mut out = Vec::new();
    for (e, path) in scene.edges.iter().zip(paths) {
        let Some(path) = path else { continue };
        let (line_w, arrow_len, arrow_half) = strength_style(e.strength);
        let (color, width_k) = edge_color(scene, e);
        let half = line_w * width_k * 0.5;
        let minor = [e.source, e.target]
            .iter()
            .any(|&i| scene.nodes.get(i).is_some_and(|n| n.kind == NodeKind::Minor));
        let style = [
            if e.strength == Strength::Weak { 1.0 } else { 0.0 },
            if minor { 1.0 } else { 0.0 },
            0.0,
            arrow_len * width_k.sqrt(),
        ];
        let total = path.length();
        let vertex = |i: usize, side: f32| EdgeVertex {
            pos: path.points[i],
            offset: path.normals[i],
            color,
            line: [side, half, path.arc[i], total - path.arc[i]],
            style,
        };
        for i in 0..path.points.len() - 1 {
            let (a0, a1, b0, b1) = (vertex(i, -1.0), vertex(i, 1.0), vertex(i + 1, -1.0), vertex(i + 1, 1.0));
            out.extend_from_slice(&[a0, a1, b1, a0, b1, b0]);
        }

        // Arrowhead: a triangle in CSS pixels around the tip.
        let tip = path.tip();
        let dir = path.tip_dir();
        let normal = [-dir[1], dir[0]];
        let k = width_k.sqrt();
        let (len, w) = (arrow_len * k, arrow_half * k);
        let corner = |offset: [f32; 2], bary: [f32; 3]| EdgeVertex {
            pos: tip,
            offset,
            color,
            line: [bary[0], bary[1], bary[2], 0.0],
            style: [0.0, style[1], 1.0, len],
        };
        out.push(corner([0.0, 0.0], [1.0, 0.0, 0.0]));
        out.push(corner([-dir[0] * len + normal[0] * w, -dir[1] * len + normal[1] * w], [0.0, 1.0, 0.0]));
        out.push(corner([-dir[0] * len - normal[0] * w, -dir[1] * len - normal[1] * w], [0.0, 0.0, 1.0]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(center: [f32; 2]) -> SceneNode {
        SceneNode {
            center,
            size: [160.0, 56.0],
            color: [1.0; 4],
            title: String::new(),
            kind: NodeKind::Major,
            root: false,
            greyed: false,
            emphasis: Emphasis::Normal,
        }
    }

    #[test]
    fn path_is_trimmed_at_both_borders() {
        let (a, b) = (node([0.0, 0.0]), node([400.0, 0.0]));
        let p = edge_path(&a, &b).unwrap();
        let first = p.points[0];
        assert!((first[0] - 80.0).abs() < 1.0, "{first:?}"); // a's right side
        let tip = p.tip();
        assert!((tip[0] - (320.0 - TIP_GAP)).abs() < 1.0, "{tip:?}"); // just outside b's left side
        assert!(p.tip_dir()[0] > 0.9);
        // Arc length grows along the path and is about the chord, plus the bend.
        assert!(p.arc.windows(2).all(|w| w[1] > w[0]));
        assert!(p.length() > 238.0 && p.length() < 260.0, "{}", p.length());
        assert!(p.points.len() > SAMPLES_MIN);
    }

    #[test]
    fn reverse_edges_bend_to_opposite_sides() {
        let (a, b) = (node([0.0, 0.0]), node([400.0, 0.0]));
        let ab = edge_path(&a, &b).unwrap().midpoint();
        let ba = edge_path(&b, &a).unwrap().midpoint();
        assert!(ab[1] * ba[1] < 0.0, "{ab:?} {ba:?}");
        assert!(ab[1].abs() > 20.0);
    }

    #[test]
    fn overlapping_boxes_have_no_edge() {
        assert!(edge_path(&node([0.0, 0.0]), &node([10.0, 5.0])).is_none());
    }

    #[test]
    fn tessellation_has_a_strip_and_an_arrowhead_per_edge() {
        let scene = Scene {
            nodes: vec![node([0.0, 0.0]), node([400.0, 100.0])],
            edges: vec![
                SceneEdge { source: 0, target: 1, strength: Strength::Weak, greyed: false, emphasis: Emphasis::Normal },
                SceneEdge { source: 1, target: 0, strength: Strength::Strong, greyed: false, emphasis: Emphasis::Dimmed },
            ],
            ..Default::default()
        };
        let paths = edge_paths(&scene);
        let verts = tessellate(&scene, &paths);
        let expected: usize = paths.iter().flatten().map(|p| (p.points.len() - 1) * 6 + 3).sum();
        assert_eq!(verts.len(), expected);
        // Weak is dashed and thinner; dimmed is faint.
        let weak = verts[0];
        assert_eq!(weak.style[0], 1.0);
        let strong = verts.iter().rev().find(|v| v.style[2] == 0.0).unwrap();
        assert!(strong.line[1] > weak.line[1]);
        assert!(strong.color[3] < weak.color[3]);
        let arrows = verts.iter().filter(|v| v.style[2] == 1.0).count();
        assert_eq!(arrows, 6);
    }

    #[test]
    fn stride_matches_attributes() {
        let last = EdgeVertex::ATTRIBUTES.last().unwrap();
        assert_eq!(size_of::<EdgeVertex>() as u64, last.offset + last.format.size());
    }
}
