//! Turns a `Graph` into node positions and keeps them moving.
//! See `docs/features/layout.md`.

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
/// Horizontal distance between a node and the next one down a chain of
/// causes, for nodes whose x isn't given by a date or a file.
pub const DEPTH_SPACING: f32 = 2.0 * NODE_W;

mod grid;
mod place;
mod timeline;

pub use grid::{col_of, overlaps, row_of, x_of_col, y_of_row};
pub use place::Overlap;
pub use timeline::{Timeline, Whisker};
use timeline::{timeline_for, whiskers_for};

/// The pairs of authored positions in `graph` that overlap, so the layout has
/// to move one of each. `cg check` warns about them.
pub fn authored_overlaps(graph: &Graph) -> Vec<Overlap> {
    place::place(graph, timeline_of(graph)).overlaps
}

fn timeline_of(graph: &Graph) -> Option<Timeline> {
    graph.timeline.then(|| timeline_for(graph)).flatten()
}

/// Node positions for one graph.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutState {
    positions: Vec<[f32; 2]>,
    whiskers: Vec<Whisker>,
    timeline: Option<Timeline>,
}

impl LayoutState {
    /// Places every node of `graph` at rest, with no two overlapping.
    pub fn new(graph: &Graph) -> Self {
        let timeline = timeline_of(graph);
        let positions = place::place(graph, timeline).anchors;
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
}
