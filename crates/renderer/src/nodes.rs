//! Node boxes: one instance per node, drawn as SDF rounded rectangles in a
//! single instanced draw call (`shaders/nodes.wgsl`).

use bytemuck::{Pod, Zeroable};

use crate::scene::{Emphasis, NodeKind, SceneNode};

/// Corner radius of a node box, in world units.
const RADIUS: f32 = 10.0;
/// Border widths, in world units.
const BORDER: f32 = 2.0;
const BORDER_ROOT: f32 = 3.5;
const BORDER_HOVERED: f32 = 3.0;
/// How much white is mixed into a minor node's fill.
const MINOR_FILL_WHITE: f32 = 0.85;
/// How much black is mixed into a major node's border.
const MAJOR_BORDER_BLACK: f32 = 0.3;
/// How much black is mixed into a hovered node's border.
const HOVERED_BORDER_BLACK: f32 = 0.45;
/// Glow around the root node and the hovered node: width in CSS pixels, opacity.
const ROOT_GLOW: (f32, f32) = (12.0, 0.35);
const HOVER_GLOW: (f32, f32) = (10.0, 0.3);
/// Opacity of nodes greyed out by a filter, and of nodes dimmed by hovering another.
pub(crate) const GREY_OPACITY: f32 = 0.3;
pub(crate) const DIM_OPACITY: f32 = 0.25;
/// How far a greyed node's colors move toward grey.
const GREY_DESATURATE: f32 = 0.8;
/// Title colors: on a dark fill, and on a light one.
const TITLE_LIGHT: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const TITLE_DARK: [f32; 4] = [0.02, 0.02, 0.03, 1.0];
/// WCAG 2.2 AA contrast for text.
const MIN_TEXT_CONTRAST: f32 = 4.5;

/// One node box. Colors are non-premultiplied sRGB, 0–1, as in CSS.
/// The field order and sizes must match `NodeInstance::ATTRIBUTES` and the shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct NodeInstance {
    /// Center of the box, in world units.
    pub center: [f32; 2],
    /// Width and height, in world units.
    pub size: [f32; 2],
    pub fill: [f32; 4],
    pub border: [f32; 4],
    /// Color of the glow outside the box; alpha 0 for none.
    pub glow: [f32; 4],
    /// Fill of the pill a minor node becomes when zoomed out.
    pub pill: [f32; 4],
    /// Corner radius and border width (world units), glow width (CSS
    /// pixels), and 1 for a minor node (which turns into a pill), else 0.
    pub shape: [f32; 4],
}

impl NodeInstance {
    pub(crate) const ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
        0 => Float32x2, // center
        1 => Float32x2, // size
        2 => Float32x4, // fill
        3 => Float32x4, // border
        4 => Float32x4, // glow
        5 => Float32x4, // pill
        6 => Float32x4, // radius, border_width, glow_px, minor
    ];

    pub(crate) fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

/// How one node looks, before it becomes instances. Titles and whiskers use
/// `title` and `opacity` too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NodeStyle {
    pub fill: [f32; 4],
    pub border: [f32; 4],
    pub title: [f32; 4],
    /// The node's category color, adjusted for greying.
    pub color: [f32; 4],
    /// Multiplies every alpha of the node, its title and its whisker.
    pub opacity: f32,
    pub border_width: f32,
    /// Glow width in CSS pixels and opacity.
    pub glow: (f32, f32),
}

pub(crate) fn style(node: &SceneNode) -> NodeStyle {
    let black = [0.0, 0.0, 0.0, 1.0];
    let white = [1.0, 1.0, 1.0, 1.0];
    let color = if node.greyed { desaturate(node.color, GREY_DESATURATE) } else { node.color };
    let (fill, mut border, title) = match node.kind {
        NodeKind::Major => (color, mix(color, black, MAJOR_BORDER_BLACK), contrasting(color)),
        NodeKind::Minor => (mix(color, white, MINOR_FILL_WHITE), color, TITLE_DARK),
    };
    let mut border_width = if node.root { BORDER_ROOT } else { BORDER };
    let mut glow = if node.root { ROOT_GLOW } else { (0.0, 0.0) };
    let mut opacity = if node.greyed { GREY_OPACITY } else { 1.0 };
    match node.emphasis {
        Emphasis::Hovered => {
            border = mix(color, black, HOVERED_BORDER_BLACK);
            border_width = border_width.max(BORDER_HOVERED);
            glow = HOVER_GLOW;
        }
        Emphasis::Dimmed => opacity *= DIM_OPACITY,
        Emphasis::Normal | Emphasis::Lit => {}
    }
    NodeStyle { fill, border, title, color, opacity, border_width, glow }
}

/// The instance for one node.
pub(crate) fn instance(node: &SceneNode) -> NodeInstance {
    let s = style(node);
    let fade = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * s.opacity];
    let glow_color = mix(s.border, [0.0, 0.0, 0.0, 1.0], 0.2);
    NodeInstance {
        center: node.center,
        size: node.size,
        fill: fade(s.fill),
        border: fade(s.border),
        glow: [glow_color[0], glow_color[1], glow_color[2], s.glow.1 * s.opacity],
        pill: fade(s.color),
        shape: [RADIUS, s.border_width, s.glow.0, if node.kind == NodeKind::Minor { 1.0 } else { 0.0 }],
    }
}

/// White text on a fill that gives it [`MIN_TEXT_CONTRAST`], else near-black,
/// which then always has it: where white falls just short, `TITLE_DARK` gets
/// at least 4.5:1.
fn contrasting(c: [f32; 4]) -> [f32; 4] {
    if contrast(TITLE_LIGHT, c) >= MIN_TEXT_CONTRAST { TITLE_LIGHT } else { TITLE_DARK }
}

/// WCAG contrast ratio of two opaque colors.
pub(crate) fn contrast(a: [f32; 4], b: [f32; 4]) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// WCAG relative luminance of an sRGB color.
pub(crate) fn luminance(c: [f32; 4]) -> f32 {
    let lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// Moves a color toward the grey of the same lightness.
fn desaturate(c: [f32; 4], t: f32) -> [f32; 4] {
    let g = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    mix(c, [g, g, g, c[3]], t)
}

/// Linear mix of two colors: `t` = 0 gives `a`, 1 gives `b`.
pub(crate) fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Converts `#rrggbb` to sRGB components, with the given alpha.
pub fn hex(rgb: u32, alpha: f32) -> [f32; 4] {
    let c = |shift: u32| ((rgb >> shift) & 0xff) as f32 / 255.0;
    [c(16), c(8), c(0), alpha]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_stride_matches_attributes() {
        let last = NodeInstance::ATTRIBUTES.last().unwrap();
        assert_eq!(size_of::<NodeInstance>() as u64, last.offset + last.format.size());
    }

    fn node(kind: NodeKind) -> SceneNode {
        SceneNode {
            center: [0.0, 0.0],
            size: [160.0, 56.0],
            color: hex(0xb03a2e, 1.0),
            title: "T".into(),
            kind,
            root: false,
            greyed: false,
            emphasis: Emphasis::Normal,
        }
    }

    #[test]
    fn kinds_and_states() {
        let major = style(&node(NodeKind::Major));
        assert_eq!(major.fill, hex(0xb03a2e, 1.0));
        assert_eq!(major.title, TITLE_LIGHT);
        let minor = style(&node(NodeKind::Minor));
        assert_eq!(minor.border, hex(0xb03a2e, 1.0));
        assert!(luminance(minor.fill) > 0.7);
        assert_eq!(minor.title, TITLE_DARK);
        // Every title is readable on its fill (WCAG 2.2 AA, 4.5:1), whatever the color.
        for rgb in (0..=0xff_u32).flat_map(|r| (0..=0xff_u32).step_by(15).map(move |g| (r << 16) | (g << 8) | (r ^ g) & 0xff)) {
            let n = style(&SceneNode { color: hex(rgb, 1.0), ..node(NodeKind::Major) });
            assert!(contrast(n.title, n.fill) >= MIN_TEXT_CONTRAST, "{rgb:06x}");
            let m = style(&SceneNode { color: hex(rgb, 1.0), ..node(NodeKind::Minor) });
            assert!(contrast(m.title, m.fill) >= MIN_TEXT_CONTRAST, "{rgb:06x} minor");
        }
        // A pale category color gets dark text on a major node.
        let pale = style(&SceneNode { color: hex(0xf4d03f, 1.0), ..node(NodeKind::Major) });
        assert_eq!(pale.title, TITLE_DARK);

        let root = style(&SceneNode { root: true, ..node(NodeKind::Major) });
        assert!(root.border_width > major.border_width && root.glow.1 > 0.0);
        let greyed = style(&SceneNode { greyed: true, ..node(NodeKind::Major) });
        assert_eq!(greyed.opacity, GREY_OPACITY);
        assert!((greyed.fill[0] - greyed.fill[1]).abs() < (major.fill[0] - major.fill[1]).abs());
        let dimmed = style(&SceneNode { emphasis: Emphasis::Dimmed, ..node(NodeKind::Major) });
        assert_eq!(dimmed.opacity, DIM_OPACITY);
        let hovered = style(&SceneNode { emphasis: Emphasis::Hovered, ..node(NodeKind::Major) });
        assert!(hovered.glow.1 > 0.0 && hovered.border_width >= BORDER_HOVERED);
        assert_eq!(style(&SceneNode { emphasis: Emphasis::Lit, ..node(NodeKind::Major) }), major);

        let inst = instance(&SceneNode { greyed: true, ..node(NodeKind::Minor) });
        assert_eq!(inst.fill[3], GREY_OPACITY);
        assert_eq!(inst.shape[3], 1.0);
    }

    #[test]
    fn hex_splits_channels() {
        assert_eq!(hex(0xff8000, 1.0), [1.0, 128.0 / 255.0, 0.0, 1.0]);
    }
}
