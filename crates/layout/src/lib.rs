//! Turns a `Graph` into node positions and keeps them moving.
//!
//! Until M3 this is a **temporary static placement** behind the M3 API
//! (`LayoutState::new`, `positions`, `whiskers`, `timeline`): M3 replaces the
//! internals and keeps the API. See `docs/features/layout.md`.

use cg_content_model::Graph;

/// Width of one grid cell, in world units.
pub const CELL_W: f32 = 40.0;
/// Height of one grid cell, in world units.
pub const CELL_H: f32 = 28.0;
/// Width of a node box, in world units (4 cells).
pub const NODE_W: f32 = 4.0 * CELL_W;
/// Height of a node box, in world units (2 cells).
pub const NODE_H: f32 = 2.0 * CELL_H;

/// The automatic time scale looks for the busiest window of this fraction of
/// the date span.
pub const WINDOW_FRACTION: f64 = 0.1;
/// Limits on the width of the whole date span, in node widths.
pub const TOTAL_WIDTH_MIN: f64 = 20.0;
pub const TOTAL_WIDTH_MAX: f64 = 400.0;
/// Space kept between auto-placed boxes, in world units.
const GAP: f32 = 8.0;

mod grid;
mod timeline;

pub use grid::{col_of, overlaps, row_of, x_of_col, y_of_row};
pub use timeline::{Timeline, Whisker};
use timeline::{timeline_for, whiskers_for};

/// Node positions for one graph.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutState {
    positions: Vec<[f32; 2]>,
    whiskers: Vec<Whisker>,
    timeline: Option<Timeline>,
}

impl LayoutState {
    /// Places every node of `graph`.
    ///
    /// Temporary rules (M2): a dated node's x is its date's midpoint on a
    /// linear scale (`timeline`). An undated node's x is its authored `x`, else
    /// its edge depth × 2 node widths. y is the authored row, else the first
    /// row (from the top, in file order) where the box overlaps nothing placed so far.
    pub fn new(graph: &Graph) -> Self {
        let timeline = graph.timeline.then(|| timeline_for(graph)).flatten();
        let depth = edge_depths(graph);
        let xs: Vec<f32> = graph
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| match (&n.date, timeline, n.position.and_then(|p| p.x)) {
                (Some(d), Some(t), _) => t.x_of_day(d.midpoint()),
                (_, _, Some(x)) => x as f32 * CELL_W,
                _ => depth[i] as f32 * 2.0 * NODE_W,
            })
            .collect();

        let mut positions = vec![[0.0f32; 2]; graph.nodes.len()];
        let mut placed: Vec<[f32; 2]> = Vec::new();
        for (i, n) in graph.nodes.iter().enumerate() {
            if let Some(p) = n.position {
                positions[i] = [xs[i], p.y as f32 * CELL_H];
                placed.push(positions[i]);
            }
        }
        for (i, n) in graph.nodes.iter().enumerate() {
            if n.position.is_some() {
                continue;
            }
            let mut row = 0i64;
            let y = loop {
                let y = row as f32 * CELL_H;
                let overlaps = placed
                    .iter()
                    .any(|p| (p[0] - xs[i]).abs() < NODE_W + GAP && (p[1] - y).abs() < NODE_H + GAP);
                if !overlaps {
                    break y;
                }
                row += 1;
            };
            positions[i] = [xs[i], y];
            placed.push(positions[i]);
        }

        let whiskers = timeline.map_or_else(Vec::new, |t| whiskers_for(graph, t));
        LayoutState { positions, whiskers, timeline }
    }

    /// The center of each node's box, in world units, in `Graph::nodes` order.
    pub fn positions(&self) -> &[[f32; 2]] {
        &self.positions
    }

    /// One whisker per node whose date is a range.
    pub fn whiskers(&self) -> &[Whisker] {
        &self.whiskers
    }

    /// The date → x mapping, in timeline mode.
    pub fn timeline(&self) -> Option<Timeline> {
        self.timeline
    }
}

/// Each node's edge depth: the longest chain of causes leading to it. Edges
/// that close a cycle are ignored, found by a depth-first search that starts
/// from nodes with no causes (in file order), then from any node not reached.
fn edge_depths(graph: &Graph) -> Vec<usize> {
    let n = graph.nodes.len();
    let index = |id: &str| graph.nodes.iter().position(|node| node.id == id);
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut has_cause = vec![false; n];
    for e in &graph.edges {
        if let (Some(s), Some(t)) = (index(&e.source), index(&e.target)) {
            out[s].push(t);
            has_cause[t] = true;
        }
    }

    // Iterative DFS; `postorder` reversed is a topological order once back edges are dropped.
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        New,
        OnStack,
        Done,
    }
    let mut mark = vec![Mark::New; n];
    let mut back = std::collections::HashSet::new();
    let mut postorder = Vec::with_capacity(n);
    let starts = (0..n).filter(|&i| !has_cause[i]).chain(0..n);
    for start in starts {
        if mark[start] != Mark::New {
            continue;
        }
        let mut stack = vec![(start, 0usize)];
        mark[start] = Mark::OnStack;
        while let Some(&mut (v, ref mut next)) = stack.last_mut() {
            if let Some(&w) = out[v].get(*next) {
                *next += 1;
                match mark[w] {
                    Mark::New => {
                        mark[w] = Mark::OnStack;
                        stack.push((w, 0));
                    }
                    Mark::OnStack => {
                        back.insert((v, w));
                    }
                    Mark::Done => {}
                }
            } else {
                mark[v] = Mark::Done;
                postorder.push(v);
                stack.pop();
            }
        }
    }

    let mut depth = vec![0usize; n];
    for &v in postorder.iter().rev() {
        for &w in &out[v] {
            if !back.contains(&(v, w)) {
                depth[w] = depth[w].max(depth[v] + 1);
            }
        }
    }
    depth
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use cg_content_model::parse_graph;

    #[test]
    fn node_is_four_by_two_cells() {
        assert_eq!((NODE_W, NODE_H), (160.0, 56.0));
    }

    pub(crate) fn graph(nodes: &[(&str, &str)]) -> Graph {
        let mut files = vec![("overview.md".to_string(), "---\ntitle: T\n---\n".to_string())];
        for (id, front) in nodes {
            files.push((format!("nodes/{id}.md"), format!("---\ntitle: {id}\n{front}---\n")));
        }
        let refs: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
        let (g, diags) = parse_graph("t", &refs, &[]);
        g.unwrap_or_else(|| panic!("{diags:?}"))
    }

    fn pos(g: &Graph, l: &LayoutState, id: &str) -> [f32; 2] {
        l.positions()[g.nodes.iter().position(|n| n.id == id).unwrap()]
    }

    #[test]
    fn dated_nodes_sit_on_their_midpoint_in_date_order() {
        let g = graph(&[
            ("a", "date: 1900\nposition: { y: 0 }\n"),
            ("b", "date: 1910\nposition: { y: 0 }\n"),
            ("c", "date: 1920..1930\nposition: { y: 4 }\n"),
        ]);
        let l = LayoutState::new(&g);
        let t = l.timeline().unwrap();
        let (a, b, c) = (pos(&g, &l, "a"), pos(&g, &l, "b"), pos(&g, &l, "c"));
        assert!(a[0] < b[0] && b[0] < c[0]);
        assert_eq!(c[1], 4.0 * CELL_H);
        let c_date = g.node("c").unwrap().date.as_ref().unwrap();
        assert!((c[0] - t.x_of_day(c_date.midpoint())).abs() < 1e-3);
        // The span is centered on x = 0.
        let first = g.node("a").unwrap().date.as_ref().unwrap().start as f64;
        assert!((t.x_of_day(first) + t.x_of_day(c_date.end as f64 + 1.0)).abs() < 1e-2);
        assert!((t.day_of_x(t.x_of_day(1234.5)) - 1234.5).abs() < 0.05);
    }

    #[test]
    fn whiskers_only_for_ranges() {
        let g = graph(&[("a", "date: 1900\n"), ("b", "date: 1914..1918\n")]);
        let l = LayoutState::new(&g);
        assert_eq!(l.whiskers().len(), 1);
        let w = l.whiskers()[0];
        assert_eq!(g.nodes[w.node].id, "b");
        let x = pos(&g, &l, "b")[0];
        assert!(w.x0 < x && x < w.x1);
        assert!(((w.x0 + w.x1) / 2.0 - x).abs() < 1e-2);
    }

    #[test]
    fn free_mode_uses_edge_depth_and_survives_cycles() {
        let g = graph(&[
            ("a", "leads_to: [{ target: b }]\n"),
            ("b", "leads_to: [{ target: c }]\n"),
            ("c", "leads_to: [{ target: a }]\n"),
            ("d", "position: { x: 10, y: 4 }\n"),
        ]);
        let l = LayoutState::new(&g);
        assert!(l.timeline().is_none());
        assert!(l.whiskers().is_empty());
        // No node without causes, so the search starts at `a` and drops c → a.
        assert_eq!(pos(&g, &l, "a")[0], 0.0);
        assert_eq!(pos(&g, &l, "b")[0], 2.0 * NODE_W);
        assert_eq!(pos(&g, &l, "c")[0], 4.0 * NODE_W);
        assert_eq!(pos(&g, &l, "d"), [10.0 * CELL_W, 4.0 * CELL_H]);
    }

    #[test]
    fn unplaced_nodes_take_the_first_free_row() {
        let g = graph(&[
            ("a", "position: { x: 0, y: 0 }\n"),
            ("b", ""),
            ("c", ""),
        ]);
        let l = LayoutState::new(&g);
        // All three are at depth 0 (x = 0); `a` holds row 0, and rows 1 and 2
        // would overlap it (a box is two rows tall, plus the gap).
        assert_eq!(pos(&g, &l, "b"), [0.0, 3.0 * CELL_H]);
        assert_eq!(pos(&g, &l, "c"), [0.0, 6.0 * CELL_H]);
    }

    #[test]
    fn undated_node_in_a_timeline_graph() {
        let g = graph(&[("a", "date: 1900\nleads_to: [{ target: b }]\n"), ("b", "")]);
        let l = LayoutState::new(&g);
        assert_eq!(pos(&g, &l, "b")[0], 2.0 * NODE_W);
    }
}
