//! Builds the renderer's `Scene` from the graph and its layout. The only
//! place that turns history (kinds, categories, the root) into styles.

use cg_content_model::{Graph, Kind, Strength as GraphStrength};
use cg_layout::{LayoutState, NODE_H, NODE_W};
use cg_renderer::{Emphasis, NodeKind, Scene, SceneEdge, SceneNode, SceneWhisker, Strength, hex};

/// Page background, matching `style.css`.
pub const BACKGROUND: u32 = 0xf7f5f0;

pub fn build(graph: &Graph, layout: &LayoutState) -> Scene {
    let root = graph.overview.root.as_deref();
    let nodes = graph
        .nodes
        .iter()
        .zip(layout.positions())
        .map(|(n, &center)| SceneNode {
            center,
            size: [NODE_W, NODE_H],
            color: parse_color(&n.color),
            title: n.title.clone(),
            kind: match n.kind {
                Kind::Major => NodeKind::Major,
                Kind::Minor => NodeKind::Minor,
            },
            root: root == Some(n.id.as_str()),
            greyed: false,
            emphasis: Emphasis::Normal,
        })
        .collect();
    let whiskers = layout.whiskers().iter().map(|w| SceneWhisker { node: w.node, x0: w.x0, x1: w.x1 }).collect();
    let index = |id: &str| graph.nodes.iter().position(|n| n.id == id);
    let edges = graph
        .edges
        .iter()
        .filter_map(|e| {
            Some(SceneEdge {
                source: index(&e.source)?,
                target: index(&e.target)?,
                strength: match e.strength {
                    GraphStrength::Weak => Strength::Weak,
                    GraphStrength::Moderate => Strength::Moderate,
                    GraphStrength::Strong => Strength::Strong,
                },
                greyed: false,
                emphasis: Emphasis::Normal,
            })
        })
        .collect();
    Scene { background: hex(BACKGROUND, 1.0), nodes, whiskers, edges }
}

/// `#rrggbb` (as content-model resolves every node color) → sRGB 0–1.
fn parse_color(s: &str) -> [f32; 4] {
    let rgb = s.strip_prefix('#').and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(0x8a9099);
    hex(rgb, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        assert_eq!(parse_color("#ff0000"), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(parse_color("nonsense"), hex(0x8a9099, 1.0));
    }
}
