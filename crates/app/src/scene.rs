//! Builds the renderer's `Scene` from the graph and its layout. The only
//! place that turns history (kinds, categories, the root) into styles.

use cg_content_model::{Graph, Kind, Strength as GraphStrength};
use cg_layout::{LayoutState, NODE_H, NODE_INSET, NODE_W};
use cg_renderer::{Emphasis, Hit, NodeKind, Scene, SceneEdge, SceneNode, SceneWhisker, Strength, hex};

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
            size: [NODE_W - 2.0 * NODE_INSET, NODE_H - 2.0 * NODE_INSET],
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

/// Sets every item's emphasis for what the pointer is over. A hovered node
/// and its direct causes and effects stay lit, with the edges joining the
/// hovered node to them highlighted; a hovered edge lights its two ends.
/// Everything else dims. With nothing hovered, everything is normal.
pub fn apply_hover(scene: &mut Scene, hovered: Option<Hit>) {
    let mut lit = vec![false; scene.nodes.len()];
    match hovered {
        Some(Hit::Node(h)) => {
            lit[h] = true;
            for e in &scene.edges {
                if e.source == h {
                    lit[e.target] = true;
                }
                if e.target == h {
                    lit[e.source] = true;
                }
            }
        }
        Some(Hit::Edge(i)) => {
            let e = scene.edges[i];
            lit[e.source] = true;
            lit[e.target] = true;
        }
        None => {}
    }
    for (i, n) in scene.nodes.iter_mut().enumerate() {
        n.emphasis = match hovered {
            None => Emphasis::Normal,
            Some(Hit::Node(h)) if h == i => Emphasis::Hovered,
            Some(_) if lit[i] => Emphasis::Lit,
            Some(_) => Emphasis::Dimmed,
        };
    }
    for (i, e) in scene.edges.iter_mut().enumerate() {
        let between_lit = lit[e.source] && lit[e.target];
        e.emphasis = match hovered {
            None => Emphasis::Normal,
            Some(Hit::Edge(h)) if h == i => Emphasis::Hovered,
            Some(Hit::Node(h)) if e.source == h || e.target == h => Emphasis::Lit,
            Some(_) if between_lit => Emphasis::Normal,
            Some(_) => Emphasis::Dimmed,
        };
    }
}

/// The tooltip for an edge: its label, else "cause → effect".
pub fn edge_tooltip(graph: &Graph, edge: &SceneEdge) -> String {
    let (source, target) = (&graph.nodes[edge.source], &graph.nodes[edge.target]);
    graph
        .edges
        .iter()
        .find(|e| e.source == source.id && e.target == target.id)
        .and_then(|e| e.label.clone())
        .unwrap_or_else(|| format!("{} → {}", source.title, target.title))
}

/// `#rrggbb` (as content-model resolves every node color) → sRGB 0–1.
fn parse_color(s: &str) -> [f32; 4] {
    let rgb = s.strip_prefix('#').and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(0x868c95);
    hex(rgb, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph() -> Graph {
        let files = [
            ("overview.md", "---\ntitle: T\n---\n"),
            ("nodes/a.md", "---\ntitle: A\nleads_to:\n  - target: b\n    label: Because\n---\n"),
            ("nodes/b.md", "---\ntitle: B\nleads_to: [{ target: c }]\n---\n"),
            ("nodes/c.md", "---\ntitle: C\nleads_to: [{ target: d }]\n---\n"),
            ("nodes/d.md", "---\ntitle: D\n---\n"),
        ];
        cg_content_model::parse_graph("t", &files, &[]).0.unwrap()
    }

    fn emphasis(s: &Scene) -> (Vec<Emphasis>, Vec<Emphasis>) {
        (s.nodes.iter().map(|n| n.emphasis).collect(), s.edges.iter().map(|e| e.emphasis).collect())
    }

    #[test]
    fn hovering_a_node_lights_its_direct_neighbours() {
        use Emphasis::*;
        let g = graph();
        let mut s = build(&g, &LayoutState::new(&g));
        apply_hover(&mut s, Some(Hit::Node(1))); // b: caused by a, leads to c
        assert_eq!(emphasis(&s), (vec![Lit, Hovered, Lit, Dimmed], vec![Lit, Lit, Dimmed]));
        apply_hover(&mut s, Some(Hit::Edge(2))); // c → d
        assert_eq!(emphasis(&s), (vec![Dimmed, Dimmed, Lit, Lit], vec![Dimmed, Dimmed, Hovered]));
        apply_hover(&mut s, None);
        assert_eq!(emphasis(&s), (vec![Normal; 4], vec![Normal; 3]));
    }

    #[test]
    fn edge_tooltips() {
        let g = graph();
        let s = build(&g, &LayoutState::new(&g));
        assert_eq!(edge_tooltip(&g, &s.edges[0]), "Because");
        assert_eq!(edge_tooltip(&g, &s.edges[1]), "B → C");
    }

    #[test]
    fn colors() {
        assert_eq!(parse_color("#ff0000"), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(parse_color("nonsense"), hex(0x868c95, 1.0));
    }

    #[test]
    fn background_matches_the_contrast_check() {
        assert_eq!(format!("#{BACKGROUND:06x}"), cg_content_model::contrast::PAGE_BACKGROUND);
        assert_eq!(parse_color("nonsense"), parse_color(cg_content_model::NEUTRAL_GREY));
    }
}
