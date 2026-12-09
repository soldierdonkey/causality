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

/// The visible box is inset by this much on each side of the footprint that
/// collides (160×56), so boxes whose footprints touch still show a gap.
pub const NODE_INSET: f32 = 4.0;

/// The simulation's fixed step, in seconds.
pub const DT: f32 = 1.0 / 120.0;
/// The most time one `step` call simulates, in seconds.
const MAX_FRAME: f32 = 0.1;
/// Strength of the spring from each body to its anchor (per second²).
const ANCHOR_K: f32 = 170.0;
/// Strength of the push between overlapping footprints (per second²), per
/// world unit of overlap, up to `PUSH_PEAK_DEPTH`.
const PUSH_K: f32 = 7500.0;
/// How deep an overlap is, in world units, when the push is strongest.
/// Deeper, the push falls away, so a node that is forced further in passes
/// through instead of jamming…
const PUSH_PEAK_DEPTH: f32 = 8.0;
/// …but only down to this fraction of the peak, so a node never rests inside
/// another.
const PUSH_FLOOR: f32 = 0.25;
/// Velocity damping (per second).
const DAMPING: f32 = 30.0;
/// The simulation sleeps when the total kinetic energy (½·speed², in world
/// units per second) falls below this…
const SLEEP_ENERGY: f32 = 0.5;
/// …and, with nothing held, every body is this close to its anchor.
const SNAP_DISTANCE: f32 = 0.1;

mod drag;
mod grid;
mod place;
mod sim;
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

/// The automatic timeline with its horizontal scale multiplied by `scale`
/// (`1.0` is the automatic one; less compacts time, so events crowd closer
/// and the placement stacks them on more rows).
fn scaled_timeline_of(graph: &Graph, scale: f64) -> Option<Timeline> {
    timeline_of(graph).map(|t| Timeline { units_per_day: t.units_per_day * scale, ..t })
}

/// The node the reader is holding.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    node: usize,
    /// From the pointer to the node's center, so the node doesn't jump.
    offset: [f32; 2],
}

/// Node positions for one graph.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutState {
    positions: Vec<[f32; 2]>,
    velocities: Vec<[f32; 2]>,
    /// Where each node comes to rest. No two overlap.
    anchors: Vec<[f32; 2]>,
    /// The anchors the graph opened with: authored or auto-placed.
    base: Vec<[f32; 2]>,
    /// Node indices in date order, then file order: who yields first.
    order: Vec<usize>,
    /// Whether each node's x comes from its date.
    x_locked: Vec<bool>,
    held: Option<Held>,
    /// Time not yet simulated, less than one step.
    pending: f32,
    asleep: bool,
    whiskers: Vec<Whisker>,
    timeline: Option<Timeline>,
    time_scale: f64,
}

impl LayoutState {
    /// Places every node of `graph` at rest, with no two overlapping, and
    /// starts asleep: nothing moves until the reader drags something.
    pub fn new(graph: &Graph) -> Self {
        Self::with_time_scale(graph, 1.0)
    }

    /// Like [`LayoutState::new`], with the timeline's horizontal scale
    /// multiplied by `time_scale` (clamped to 0.01–1): the reader compacting
    /// time to see more of the graph at once. It changes nothing in a graph
    /// with no timeline.
    pub fn with_time_scale(graph: &Graph, time_scale: f64) -> Self {
        let time_scale = time_scale.clamp(0.01, 1.0);
        let timeline = scaled_timeline_of(graph, time_scale);
        let placement = place::place(graph, timeline);
        let whiskers = timeline.map_or_else(Vec::new, |t| whiskers_for(graph, t));
        LayoutState {
            positions: placement.anchors.clone(),
            velocities: vec![[0.0; 2]; graph.nodes.len()],
            base: placement.anchors.clone(),
            anchors: placement.anchors,
            order: placement.order,
            x_locked: placement.x_locked,
            held: None,
            pending: 0.0,
            asleep: true,
            whiskers,
            timeline,
            time_scale,
        }
    }

    /// The factor this layout's time scale was compacted by (1 is the automatic scale).
    pub fn time_scale(&self) -> f64 {
        self.time_scale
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
    fn a_compacted_timeline_brings_dated_nodes_closer_and_keeps_them_apart() {
        let g = graph(&[
            ("a", "date: 1900\nposition: { y: 0 }\n"),
            ("b", "date: 1901\n"),
            ("c", "date: 1950\nposition: { y: 0 }\n"),
        ]);
        let full = LayoutState::new(&g);
        let half = LayoutState::with_time_scale(&g, 0.5);
        let width = |l: &LayoutState| pos(&g, l, "c")[0] - pos(&g, l, "a")[0];
        assert!((width(&half) / width(&full) - 0.5).abs() < 1e-3);
        assert_eq!(half.time_scale(), 0.5);
        let tiny = LayoutState::with_time_scale(&g, 0.01);
        assert!(width(&tiny) < width(&full) / 50.0);
        // Nodes that now share an x are on different rows.
        let (a, b) = (pos(&g, &tiny, "a"), pos(&g, &tiny, "b"));
        assert!((a[0] - b[0]).abs() < NODE_W && (a[1] - b[1]).abs() >= NODE_H - 1e-3);
        assert_eq!(LayoutState::with_time_scale(&g, 7.0).time_scale(), 1.0);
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
