//! Node boxes: one instance per node, drawn as SDF rounded rectangles in a
//! single instanced draw call (`shaders/nodes.wgsl`).

use bytemuck::{Pod, Zeroable};

use crate::scene::{NodeKind, SceneNode};

/// Corner radius of a node box, in world units.
const RADIUS: f32 = 10.0;
/// Border width, in world units.
const BORDER: f32 = 2.0;
/// How much white is mixed into a minor node's fill.
const MINOR_FILL_WHITE: f32 = 0.85;
/// How much black is mixed into a major node's border.
const MAJOR_BORDER_BLACK: f32 = 0.3;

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
    /// Corner radius, in world units.
    pub radius: f32,
    /// Border width, in world units.
    pub border_width: f32,
    pub _pad: [f32; 2],
}

impl NodeInstance {
    pub(crate) const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
        0 => Float32x2, // center
        1 => Float32x2, // size
        2 => Float32x4, // fill
        3 => Float32x4, // border
        4 => Float32x4, // radius, border_width, pad
    ];

    pub(crate) fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

/// The instance for one node, styled by its kind.
pub(crate) fn instance(node: &SceneNode) -> NodeInstance {
    let (fill, border) = match node.kind {
        NodeKind::Major => (node.color, mix(node.color, [0.0, 0.0, 0.0, node.color[3]], MAJOR_BORDER_BLACK)),
        NodeKind::Minor => (mix(node.color, [1.0, 1.0, 1.0, node.color[3]], MINOR_FILL_WHITE), node.color),
    };
    NodeInstance {
        center: node.center,
        size: node.size,
        fill,
        border,
        radius: RADIUS,
        border_width: BORDER,
        _pad: [0.0; 2],
    }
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

    #[test]
    fn hex_splits_channels() {
        assert_eq!(hex(0xff8000, 1.0), [1.0, 128.0 / 255.0, 0.0, 1.0]);
    }
}
