//! Picking: what is under the pointer. Node rectangles and the segments of
//! each edge's sampled curve (`EdgePath`, the same one that is drawn) go
//! into a uniform spatial grid; a query looks only at the point's cell.
//! Nodes win over edges, and a later node over an earlier one, as drawn.

use std::collections::HashMap;

use crate::camera::SCALE_MIN;
use crate::edges::{self, EdgePath};
use crate::scene::{Rect, Scene};

/// Width of the clickable band around an edge, in CSS pixels.
pub const EDGE_HIT_PX: f32 = 14.0;
/// Side of a grid cell, in world units.
const CELL: f32 = 256.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// Index into `Scene::nodes`.
    Node(usize),
    /// Index into `Scene::edges`.
    Edge(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Node(usize),
    /// Edge index and the index of the segment's first point.
    Segment(usize, usize),
}

pub struct Picker {
    nodes: Vec<Rect>,
    paths: Vec<Option<EdgePath>>,
    grid: HashMap<(i32, i32), Vec<Item>>,
}

impl Picker {
    pub fn new(scene: &Scene) -> Self {
        Self::with_paths(scene, edges::edge_paths(scene))
    }

    /// Uses edge paths already computed for `scene` (`edges::edge_paths`).
    pub fn with_paths(scene: &Scene, paths: Vec<Option<EdgePath>>) -> Self {
        let mut picker = Picker { nodes: scene.nodes.iter().map(|n| n.rect()).collect(), paths, grid: HashMap::new() };
        for i in 0..picker.nodes.len() {
            picker.insert(picker.nodes[i], Item::Node(i));
        }
        // Edge segments are inserted with the widest band they can have
        // (at the smallest scale), so a query never misses one.
        let reach = EDGE_HIT_PX * 0.5 / SCALE_MIN;
        let mut segments = Vec::new();
        for (e, path) in picker.paths.iter().enumerate() {
            let Some(path) = path else { continue };
            for (s, w) in path.points.windows(2).enumerate() {
                let r = Rect {
                    min: [w[0][0].min(w[1][0]) - reach, w[0][1].min(w[1][1]) - reach],
                    max: [w[0][0].max(w[1][0]) + reach, w[0][1].max(w[1][1]) + reach],
                };
                segments.push((r, Item::Segment(e, s)));
            }
        }
        for (r, item) in segments {
            picker.insert(r, item);
        }
        picker
    }

    fn insert(&mut self, r: Rect, item: Item) {
        let (x0, y0) = cell_of(r.min);
        let (x1, y1) = cell_of(r.max);
        for x in x0..=x1 {
            for y in y0..=y1 {
                self.grid.entry((x, y)).or_default().push(item);
            }
        }
    }

    /// What is at `world` when one world unit is `scale` CSS pixels.
    pub fn pick(&self, world: [f32; 2], scale: f32) -> Option<Hit> {
        let items = self.grid.get(&cell_of(world))?;
        let node = items
            .iter()
            .filter_map(|it| match *it {
                Item::Node(i) if self.nodes[i].contains(world) => Some(i),
                _ => None,
            })
            .max();
        if let Some(i) = node {
            return Some(Hit::Node(i));
        }
        let band = EDGE_HIT_PX * 0.5 / scale.max(1e-6);
        items
            .iter()
            .filter_map(|it| match *it {
                Item::Segment(e, s) => {
                    let p = &self.paths[e].as_ref()?.points;
                    let d = distance_to_segment(world, p[s], p[s + 1]);
                    (d <= band).then_some((e, d))
                }
                Item::Node(_) => None,
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(e, _)| Hit::Edge(e))
    }

    /// The edge paths picking uses, in `Scene::edges` order.
    pub fn paths(&self) -> &[Option<EdgePath>] {
        &self.paths
    }
}

fn cell_of(p: [f32; 2]) -> (i32, i32) {
    ((p[0] / CELL).floor() as i32, (p[1] / CELL).floor() as i32)
}

fn distance_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if len2 > 0.0 { (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / len2).clamp(0.0, 1.0) } else { 0.0 };
    edges::dist(p, [a[0] + ab[0] * t, a[1] + ab[1] * t])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Emphasis, NodeKind, SceneEdge, SceneNode, Strength};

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

    fn edge(source: usize, target: usize) -> SceneEdge {
        SceneEdge { source, target, strength: Strength::Moderate, greyed: false, emphasis: Emphasis::Normal }
    }

    fn scene() -> Scene {
        Scene {
            nodes: vec![node([0.0, 0.0]), node([600.0, 0.0]), node([300.0, 400.0])],
            edges: vec![edge(0, 1), edge(1, 0)],
            ..Default::default()
        }
    }

    #[test]
    fn nodes_are_hit_inside_their_box() {
        let p = Picker::new(&scene());
        assert_eq!(p.pick([0.0, 0.0], 1.0), Some(Hit::Node(0)));
        assert_eq!(p.pick([79.0, 27.0], 1.0), Some(Hit::Node(0)));
        assert_eq!(p.pick([300.0, 420.0], 1.0), Some(Hit::Node(2)));
        assert_eq!(p.pick([300.0, 300.0], 1.0), None);
        // Far outside the grid.
        assert_eq!(p.pick([-1e6, 1e6], 1.0), None);
    }

    #[test]
    fn edges_are_hit_within_the_band() {
        let s = scene();
        let p = Picker::new(&s);
        let path = p.paths()[0].as_ref().unwrap();
        let mid = path.midpoint();
        assert_eq!(p.pick(mid, 1.0), Some(Hit::Edge(0)));
        // 6 px away hits at scale 1; at scale 0.5 the same world distance is 3 px.
        let n = path.normals[path.normals.len() / 2];
        assert_eq!(p.pick([mid[0] + n[0] * 6.0, mid[1] + n[1] * 6.0], 1.0), Some(Hit::Edge(0)));
        assert_eq!(p.pick([mid[0] + n[0] * 9.0, mid[1] + n[1] * 9.0], 1.0), None);
        assert_eq!(p.pick([mid[0] + n[0] * 9.0, mid[1] + n[1] * 9.0], 0.5), Some(Hit::Edge(0)));
        // The reverse edge bends the other way and is picked on its own side.
        let back = p.paths()[1].as_ref().unwrap().midpoint();
        assert_eq!(p.pick(back, 1.0), Some(Hit::Edge(1)));
    }

    #[test]
    fn arrowheads_are_hit() {
        let p = Picker::new(&scene());
        let tip = p.paths()[0].as_ref().unwrap().tip();
        // Just before the tip, where the arrowhead is drawn.
        assert_eq!(p.pick([tip[0] - 4.0, tip[1]], 1.0), Some(Hit::Edge(0)));
    }

    #[test]
    fn nodes_win_over_edges_and_later_nodes_win() {
        let mut s = scene();
        // A node sitting on edge 0's midpoint, then one on top of node 0.
        let mid = Picker::new(&s).paths()[0].as_ref().unwrap().midpoint();
        s.nodes.push(node(mid));
        s.nodes.push(node([10.0, 10.0]));
        let p = Picker::new(&s);
        assert_eq!(p.pick(mid, 1.0), Some(Hit::Node(3)));
        assert_eq!(p.pick([0.0, 0.0], 1.0), Some(Hit::Node(4)));
    }
}
