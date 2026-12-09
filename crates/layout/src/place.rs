//! Where every node comes to rest: authored positions, auto-placement of the
//! rest, and the settle pass that removes overlaps.

use cg_content_model::Graph;

use crate::grid::{col_of, nearest_free, overlaps, row_of, x_of_col, y_of_row};
use crate::{DEPTH_SPACING, Timeline};

/// Two authored positions that can't both be kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overlap {
    /// Index into `Graph::nodes` of the node that stays.
    pub kept: usize,
    /// Index of the later node, which is moved to a free cell.
    pub moved: usize,
    /// The row the moved node was written on.
    pub row: i64,
}

pub(crate) struct Placement {
    /// The rest position of each node, in `Graph::nodes` order. No two overlap.
    pub anchors: Vec<[f32; 2]>,
    /// Whether each node's x comes from its date.
    pub x_locked: Vec<bool>,
    /// Every node index in date order, then file order; undated nodes last.
    pub order: Vec<usize>,
    pub overlaps: Vec<Overlap>,
}

/// Places every node.
///
/// 1. Nodes whose file gives their full place (a `position`, with `x` unless
///    the date gives it) take it, in date then file order. A later node that
///    would overlap an earlier one is moved to its nearest free cell, after
///    all the others have theirs.
/// 2. The rest are placed one by one into a free row: dated nodes in date
///    order, then undated ones from causes to effects.
pub(crate) fn place(graph: &Graph, timeline: Option<Timeline>) -> Placement {
    let n = graph.nodes.len();
    let dated_x: Vec<Option<f32>> = graph
        .nodes
        .iter()
        .map(|node| Some(timeline?.x_of_day(node.date.as_ref()?.midpoint())))
        .collect();
    let x_locked: Vec<bool> = dated_x.iter().map(Option::is_some).collect();
    let midpoint = |i: usize| graph.nodes[i].date.as_ref().map_or(f64::INFINITY, |d| d.midpoint());
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| midpoint(a).total_cmp(&midpoint(b)).then(a.cmp(&b)));

    let mut anchors = vec![[0.0f32; 2]; n];
    let authored_x = |i: usize| dated_x[i].or_else(|| graph.nodes[i].position?.x.map(x_of_col));
    let mut fixed = Vec::new();
    for &i in &order {
        if let (Some(p), Some(x)) = (graph.nodes[i].position, authored_x(i)) {
            anchors[i] = [x, y_of_row(p.y)];
            fixed.push(i);
        }
    }
    let (mut placed, conflicts) = settle(&mut anchors, &x_locked, &fixed);
    let overlaps = conflicts
        .into_iter()
        .map(|(kept, moved)| Overlap { kept, moved, row: graph.nodes[moved].position.map_or(0, |p| p.y) })
        .collect();

    // The rest, each into a free row at the x it belongs at.
    let links = Links::new(graph);
    let depth = edge_depths(&links);
    let mut rest: Vec<usize> = order.iter().copied().filter(|i| !fixed.contains(i)).collect();
    rest.sort_by_key(|&i| (!x_locked[i], if x_locked[i] { 0 } else { depth[i] }));
    let mut is_placed = vec![false; n];
    for &i in &placed {
        is_placed[i] = true;
    }
    for i in rest {
        let x = authored_x(i).unwrap_or_else(|| {
            if timeline.is_some() {
                x_between(&anchors, &is_placed, &links, i)
            } else {
                depth[i] as f32 * DEPTH_SPACING
            }
        });
        let row = graph.nodes[i].position.map_or_else(
            || {
                let ys: Vec<f32> = links.causes[i]
                    .iter()
                    .chain(&links.effects[i])
                    .filter(|&&j| is_placed[j])
                    .map(|&j| anchors[j][1])
                    .collect();
                row_of(ys.iter().sum::<f32>() / ys.len().max(1) as f32)
            },
            |p| p.y,
        );
        // x is already decided here, so only the row is searched.
        anchors[i] = nearest_free([x, y_of_row(row)], true, |p| {
            placed.iter().all(|&j| !crate::grid::overlaps(p, anchors[j]))
        });
        placed.push(i);
        is_placed[i] = true;
    }

    Placement { anchors, x_locked, order, overlaps }
}

/// Settles `nodes`, whose wanted anchors are in `anchors`: in the order
/// given, each keeps its anchor unless it overlaps one already kept. The
/// others then move to their nearest free cell. Returns the settled nodes and
/// each conflict as (kept, moved).
pub(crate) fn settle(
    anchors: &mut [[f32; 2]],
    x_locked: &[bool],
    nodes: &[usize],
) -> (Vec<usize>, Vec<(usize, usize)>) {
    let mut placed: Vec<usize> = Vec::with_capacity(nodes.len());
    let mut conflicts = Vec::new();
    for &i in nodes {
        match placed.iter().find(|&&j| overlaps(anchors[i], anchors[j])) {
            Some(&j) => conflicts.push((j, i)),
            None => placed.push(i),
        }
    }
    for &(_, i) in &conflicts {
        anchors[i] = nearest_free(anchors[i], x_locked[i], |p| placed.iter().all(|&j| !overlaps(p, anchors[j])));
        placed.push(i);
    }
    (placed, conflicts)
}

/// The x of an undated node in a timeline graph: between its placed causes
/// and effects, snapped to a column.
fn x_between(anchors: &[[f32; 2]], is_placed: &[bool], links: &Links, i: usize) -> f32 {
    let xs = |nodes: &[usize]| nodes.iter().filter(|&&j| is_placed[j]).map(|&j| anchors[j][0]).collect::<Vec<_>>();
    let after_causes = xs(&links.causes[i]).into_iter().reduce(f32::max);
    let before_effects = xs(&links.effects[i]).into_iter().reduce(f32::min);
    let x = match (after_causes, before_effects) {
        (Some(a), Some(b)) => (a + b) / 2.0,
        (Some(a), None) => a + DEPTH_SPACING,
        (None, Some(b)) => b - DEPTH_SPACING,
        (None, None) => 0.0,
    };
    x_of_col(col_of(x))
}

/// Each node's direct causes and effects, as indices.
struct Links {
    causes: Vec<Vec<usize>>,
    effects: Vec<Vec<usize>>,
}

impl Links {
    fn new(graph: &Graph) -> Self {
        let n = graph.nodes.len();
        let index = |id: &str| graph.nodes.iter().position(|node| node.id == id);
        let mut links = Links { causes: vec![Vec::new(); n], effects: vec![Vec::new(); n] };
        for e in &graph.edges {
            if let (Some(s), Some(t)) = (index(&e.source), index(&e.target)) {
                links.effects[s].push(t);
                links.causes[t].push(s);
            }
        }
        links
    }
}

/// Each node's edge depth: the longest chain of causes leading to it. Edges
/// that close a cycle are ignored, found by a depth-first search that starts
/// from nodes with no causes (in file order), then from any node not reached.
fn edge_depths(links: &Links) -> Vec<usize> {
    let out = &links.effects;
    let n = out.len();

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
    let starts = (0..n).filter(|&i| links.causes[i].is_empty()).chain(0..n);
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
mod tests {
    use super::*;
    use crate::tests::graph;
    use crate::timeline::timeline_for;
    use crate::{CELL_H, CELL_W};

    fn run(nodes: &[(&str, &str)]) -> (Graph, Placement) {
        let g = graph(nodes);
        let t = g.timeline.then(|| timeline_for(&g)).flatten();
        let p = place(&g, t);
        for i in 0..p.anchors.len() {
            for j in 0..i {
                assert!(!overlaps(p.anchors[i], p.anchors[j]), "{i} and {j} overlap: {:?}", p.anchors);
            }
        }
        (g, p)
    }

    fn at(g: &Graph, p: &Placement, id: &str) -> [f32; 2] {
        p.anchors[g.nodes.iter().position(|n| n.id == id).unwrap()]
    }

    fn cell(col: i64, row: i64) -> [f32; 2] {
        [col as f32 * CELL_W, row as f32 * CELL_H]
    }

    #[test]
    fn free_mode_goes_left_to_right_by_depth_and_survives_cycles() {
        let (g, p) = run(&[
            ("a", "leads_to: [{ target: b }]\n"),
            ("b", "leads_to: [{ target: c }]\n"),
            ("c", "leads_to: [{ target: a }]\n"),
            ("d", "position: { x: 10, y: 4 }\n"),
        ]);
        // No node without causes, so the search starts at `a` and drops c → a.
        assert_eq!(at(&g, &p, "a"), cell(0, 0));
        assert_eq!(at(&g, &p, "b"), cell(8, 0));
        // c's spot at column 16 is free too.
        assert_eq!(at(&g, &p, "c"), cell(16, 0));
        assert_eq!(at(&g, &p, "d"), cell(10, 4));
    }

    #[test]
    fn free_rows_are_taken_nearest_first() {
        let (g, p) = run(&[("a", "position: { x: 0, y: 0 }\n"), ("b", ""), ("c", "")]);
        // All at depth 0 (x = 0); a box is two rows tall.
        assert_eq!(at(&g, &p, "b"), cell(0, 2));
        assert_eq!(at(&g, &p, "c"), cell(0, -2));
    }

    #[test]
    fn an_unplaced_node_goes_near_its_neighbours() {
        let (g, p) = run(&[
            ("a", "position: { x: 0, y: 10 }\nleads_to: [{ target: c }]\n"),
            ("b", "position: { x: 0, y: 20 }\nleads_to: [{ target: c }]\n"),
            ("c", ""),
        ]);
        assert_eq!(at(&g, &p, "c"), cell(8, 15));
    }

    #[test]
    fn a_row_alone_is_kept_in_free_mode() {
        let (g, p) = run(&[("a", "position: { y: 5 }\n")]);
        assert_eq!(at(&g, &p, "a"), cell(0, 5));
    }

    #[test]
    fn the_later_of_two_overlapping_nodes_moves() {
        // `a` is later in time than `b`, so `a` yields, whatever the file order.
        let (g, p) = run(&[
            ("a", "date: 1901\nposition: { y: 4 }\n"),
            ("b", "date: 1900\nposition: { y: 4 }\n"),
            ("far", "date: 2000\n"),
        ]);
        assert_eq!(at(&g, &p, "b")[1], 4.0 * CELL_H);
        assert_ne!(at(&g, &p, "a")[1], 4.0 * CELL_H);
        assert_eq!(p.overlaps, [Overlap { kept: 1, moved: 0, row: 4 }]);
    }

    #[test]
    fn a_moved_node_does_not_push_a_third_off_its_row() {
        let (g, p) = run(&[
            ("a", "position: { x: 0, y: 0 }\n"),
            ("b", "position: { x: 0, y: 0 }\n"),
            ("c", "position: { x: 0, y: 2 }\n"),
        ]);
        assert_eq!(at(&g, &p, "c"), cell(0, 2));
        assert_eq!(at(&g, &p, "b"), cell(0, -2));
        assert_eq!(p.overlaps.len(), 1);
    }

    #[test]
    fn undated_nodes_sit_between_causes_and_effects() {
        let (g, p) = run(&[
            ("a", "date: 1900\nleads_to: [{ target: u }]\n"),
            ("u", "leads_to: [{ target: b }]\n"),
            ("b", "date: 2000\n"),
            ("after", "caused_by: [{ target: b }]\n"),
            ("before", "leads_to: [{ target: a }]\n"),
        ]);
        let (a, u, b) = (at(&g, &p, "a"), at(&g, &p, "u"), at(&g, &p, "b"));
        assert!((u[0] - (a[0] + b[0]) / 2.0).abs() <= CELL_W / 2.0);
        assert!((at(&g, &p, "after")[0] - (b[0] + DEPTH_SPACING)).abs() <= CELL_W / 2.0);
        assert!((at(&g, &p, "before")[0] - (a[0] - DEPTH_SPACING)).abs() <= CELL_W / 2.0);
        // Undated x is a whole number of cells.
        assert_eq!(u[0], x_of_col(col_of(u[0])));
    }
}
