//! Straight anti-aliased line segments: whiskers (with their end caps) and
//! the time gridlines, in one instanced pass (`shaders/segments.wgsl`).
//! Length is in world units, width in CSS pixels.

use bytemuck::{Pod, Zeroable};

use crate::nodes;
use crate::scene::{Rect, Scene};

/// Whisker line width, in CSS pixels.
const WHISKER_WIDTH_PX: f32 = 1.5;
/// Height of a whisker's end caps, in world units: shorter than a node box,
/// so a whisker narrower than its box hides entirely behind it.
const WHISKER_CAP: f32 = 20.0;
/// Opacity of a whisker, before greying and dimming.
const WHISKER_ALPHA: f32 = 0.55;

/// One segment. Must match `SegmentInstance::ATTRIBUTES` and `segments.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct SegmentInstance {
    /// End points, in world units.
    pub a: [f32; 2],
    pub b: [f32; 2],
    /// Non-premultiplied sRGB.
    pub color: [f32; 4],
    /// x: width in CSS pixels.
    pub params: [f32; 4],
}

impl SegmentInstance {
    pub(crate) const ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
        0 => Float32x2, // a
        1 => Float32x2, // b
        2 => Float32x4, // color
        3 => Float32x4, // width_px, -, -, -
    ];

    pub(crate) fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBUTES,
        }
    }

    fn new(a: [f32; 2], b: [f32; 2], width_px: f32, color: [f32; 4]) -> Self {
        SegmentInstance { a, b, color, params: [width_px, 0.0, 0.0, 0.0] }
    }
}

/// Each whisker is three segments: `|----|`, in its node's color.
pub(crate) fn whiskers(scene: &Scene) -> Vec<SegmentInstance> {
    let mut out = Vec::with_capacity(scene.whiskers.len() * 3);
    for w in &scene.whiskers {
        let Some(node) = scene.nodes.get(w.node) else { continue };
        let style = nodes::style(node);
        let c = style.color;
        let color = [c[0], c[1], c[2], c[3] * WHISKER_ALPHA * style.opacity];
        let y = node.center[1];
        let h = WHISKER_CAP * 0.5;
        out.push(SegmentInstance::new([w.x0, y], [w.x1, y], WHISKER_WIDTH_PX, color));
        out.push(SegmentInstance::new([w.x0, y - h], [w.x0, y + h], WHISKER_WIDTH_PX, color));
        out.push(SegmentInstance::new([w.x1, y - h], [w.x1, y + h], WHISKER_WIDTH_PX, color));
    }
    out
}

/// A vertical time gridline, built by the app from the ruler's ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gridline {
    /// World x.
    pub x: f32,
    pub width_px: f32,
    /// Non-premultiplied sRGB.
    pub color: [f32; 4],
}

/// Vertical lines across `visible` at each gridline's x.
pub(crate) fn gridlines(lines: &[Gridline], visible: Rect) -> Vec<SegmentInstance> {
    lines
        .iter()
        .map(|g| SegmentInstance::new([g.x, visible.min[1]], [g.x, visible.max[1]], g.width_px, g.color))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Emphasis, NodeKind, SceneNode, SceneWhisker};

    #[test]
    fn stride_matches_attributes() {
        let last = SegmentInstance::ATTRIBUTES.last().unwrap();
        assert_eq!(size_of::<SegmentInstance>() as u64, last.offset + last.format.size());
    }

    #[test]
    fn gridlines_span_the_view() {
        let v = Rect { min: [-10.0, -50.0], max: [10.0, 70.0] };
        let g = gridlines(&[Gridline { x: 3.0, width_px: 1.0, color: [0.0; 4] }], v);
        assert_eq!((g[0].a, g[0].b), ([3.0, -50.0], [3.0, 70.0]));
    }

    #[test]
    fn whisker_is_a_line_and_two_caps() {
        let node = SceneNode {
            center: [50.0, 100.0],
            size: [160.0, 56.0],
            color: [1.0, 0.0, 0.0, 1.0],
            title: String::new(),
            kind: NodeKind::Major,
            root: false,
            greyed: true,
            emphasis: Emphasis::Normal,
        };
        let scene = Scene { nodes: vec![node], whiskers: vec![SceneWhisker { node: 0, x0: -200.0, x1: 300.0 }], ..Default::default() };
        let segs = whiskers(&scene);
        assert_eq!(segs.len(), 3);
        assert_eq!((segs[0].a, segs[0].b), ([-200.0, 100.0], [300.0, 100.0]));
        assert_eq!(segs[1].a[0], -200.0);
        assert!(segs[1].b[1] - segs[1].a[1] < 56.0);
        assert_eq!(segs[2].a[0], 300.0);
        // Greyed with its node.
        assert!((segs[0].color[3] - WHISKER_ALPHA * nodes::GREY_OPACITY).abs() < 1e-6);
    }
}
