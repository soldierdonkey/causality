//! Dragging: holding a node, and where everything comes to rest on release.

use cg_content_model::{Graph, Position};

use crate::grid::{cell_position, col_of, nearest_free, overlaps, row_of, x_of_col, y_of_row};
use crate::place::settle;
use crate::{Held, LayoutState};

impl LayoutState {
    /// Picks up `node` with the pointer at `pointer` (world units). The node
    /// stays where it is relative to the pointer until released.
    pub fn drag_start(&mut self, node: usize, pointer: [f32; 2]) {
        if node >= self.positions.len() {
            return;
        }
        self.drag_end();
        let p = self.positions[node];
        self.held = Some(Held { node, offset: [p[0] - pointer[0], p[1] - pointer[1]] });
        self.velocities[node] = [0.0; 2];
        self.wake();
    }

    /// Moves the held node with the pointer. A dated node only moves
    /// vertically.
    pub fn drag_move(&mut self, pointer: [f32; 2]) {
        let Some(Held { node, offset }) = self.held else { return };
        if !pointer.iter().all(|v| v.is_finite()) {
            return;
        }
        let x = if self.x_locked[node] { self.anchors[node][0] } else { pointer[0] + offset[0] };
        self.positions[node] = [x, pointer[1] + offset[1]];
        self.wake();
    }

    /// Releases the held node. The dropped node wins: its anchor snaps to the
    /// nearest cell, even an occupied one. Each node whose anchor now overlaps
    /// it moves to its nearest free cell; every other node keeps its anchor
    /// and springs back to it.
    pub fn drag_end(&mut self) {
        let Some(Held { node, .. }) = self.held.take() else { return };
        let p = self.positions[node];
        let x = if self.x_locked[node] { self.anchors[node][0] } else { x_of_col(col_of(p[0])) };
        self.anchors[node] = [x, y_of_row(row_of(p[1]))];

        let dropped = self.anchors[node];
        let (displaced, mut kept): (Vec<usize>, Vec<usize>) = self
            .order
            .iter()
            .copied()
            .filter(|&i| i != node)
            .partition(|&i| overlaps(self.anchors[i], dropped));
        kept.push(node);
        for i in displaced {
            let anchors = &self.anchors;
            let free = nearest_free(anchors[i], self.x_locked[i], |p| kept.iter().all(|&j| !overlaps(p, anchors[j])));
            self.anchors[i] = free;
            kept.push(i);
        }
        self.wake();
    }

    /// The node being dragged.
    pub fn held(&self) -> Option<usize> {
        self.held.map(|h| h.node)
    }

    /// Puts saved anchors back, before the first frame: nodes rest on them at
    /// once. Saved nodes take precedence; any other node they now overlap
    /// moves to a free cell. A dated node's saved `x` is ignored.
    pub fn restore(&mut self, saved: &[(usize, Position)]) {
        self.anchors.clone_from(&self.base);
        let mut is_saved = vec![false; self.anchors.len()];
        for &(i, p) in saved {
            let Some(base) = self.base.get(i) else { continue };
            let x = match p.x {
                Some(col) if !self.x_locked[i] => x_of_col(col),
                _ => base[0],
            };
            self.anchors[i] = [x, y_of_row(p.y)];
            is_saved[i] = true;
        }
        let (mut nodes, rest): (Vec<usize>, Vec<usize>) = self.order.iter().partition(|&&i| is_saved[i]);
        nodes.extend(rest);
        settle(&mut self.anchors, &self.x_locked, &nodes);
        self.positions.clone_from(&self.anchors);
        self.velocities.fill([0.0; 2]);
        self.held = None;
        self.asleep = true;
    }

    /// Sends every node gliding back to the anchor the graph opened with.
    pub fn reset(&mut self) {
        self.held = None;
        self.anchors.clone_from(&self.base);
        self.wake();
    }

    /// Puts every node on its anchor at once and goes to sleep, instead of
    /// letting the springs glide them there: for readers who asked for less
    /// motion. Call it after [`drag_end`](Self::drag_end) or
    /// [`reset`](Self::reset). Does nothing while a node is held.
    pub fn settle_now(&mut self) {
        if self.held.is_some() {
            return;
        }
        self.positions.clone_from(&self.anchors);
        self.velocities.fill([0.0; 2]);
        self.pending = 0.0;
        self.asleep = true;
    }

    /// Every node whose anchor differs from what its file says: dragged,
    /// displaced, auto-placed and settle-moved ones. Writing these into the
    /// files freezes the layout as it is now. `graph` is the one this layout
    /// was made from.
    pub fn file_changes(&self, graph: &Graph) -> Vec<(usize, Position)> {
        graph
            .nodes
            .iter()
            .zip(&self.anchors)
            .zip(&self.x_locked)
            .enumerate()
            .filter_map(|(i, ((node, &anchor), &locked))| {
                let now = cell_position(anchor, locked);
                (node.position != Some(now)).then_some((i, now))
            })
            .collect()
    }

    /// Every node whose anchor differs from where it was when the graph was
    /// opened (authored or auto-placed): what the reader moved or displaced.
    pub fn changed_anchors(&self) -> Vec<(usize, Position)> {
        (0..self.anchors.len())
            .filter_map(|i| {
                let now = cell_position(self.anchors[i], self.x_locked[i]);
                (now != cell_position(self.base[i], self.x_locked[i])).then_some((i, now))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use cg_content_model::{Graph, Position};

    use crate::sim::tests::run_to_sleep;
    use crate::tests::graph;
    use crate::{CELL_H, CELL_W, LayoutState};

    fn free_graph() -> Graph {
        graph(&[
            ("a", "position: { x: 0, y: 0 }\n"),
            ("b", "position: { x: 0, y: 4 }\n"),
            ("c", "position: { x: 20, y: 0 }\n"),
        ])
    }

    fn at(col: i64, row: i64) -> Position {
        Position { x: Some(col), y: row }
    }

    /// Drags node `i` so its center follows the pointer to `to`, then drops it.
    fn drag(l: &mut LayoutState, i: usize, to: [f32; 2]) {
        l.drag_start(i, l.positions()[i]);
        l.drag_move(to);
        for _ in 0..30 {
            l.step(1.0 / 60.0);
        }
        l.drag_end();
        run_to_sleep(l);
    }

    #[test]
    fn the_grab_point_is_kept() {
        let mut l = LayoutState::new(&free_graph());
        l.drag_start(0, [50.0, 10.0]);
        l.drag_move([250.0, 110.0]);
        assert_eq!(l.positions()[0], [200.0, 100.0]);
        assert_eq!(l.held(), Some(0));
    }

    #[test]
    fn a_drop_snaps_to_the_nearest_cell() {
        let mut l = LayoutState::new(&free_graph());
        drag(&mut l, 0, [10.3 * CELL_W, 9.8 * CELL_H]);
        assert_eq!(l.positions()[0], [10.0 * CELL_W, 10.0 * CELL_H]);
        assert_eq!(l.changed_anchors(), [(0, at(10, 10))]);
        assert_eq!(l.held(), None);
    }

    #[test]
    fn the_dropped_node_wins_and_the_neighbour_moves() {
        let mut l = LayoutState::new(&free_graph());
        // Drop `a` one row above `b`'s anchor: they would overlap.
        drag(&mut l, 0, [0.0, 3.0 * CELL_H]);
        // `b` goes to its nearest free cell from row 4: one down, on row 5.
        assert_eq!(l.changed_anchors(), [(0, at(0, 3)), (1, at(0, 5))]);
        assert_eq!(l.positions()[1], [0.0, 5.0 * CELL_H]);
        assert_eq!(l.positions()[2], [20.0 * CELL_W, 0.0]);
    }

    #[test]
    fn neighbours_that_do_not_overlap_the_drop_spring_back() {
        let mut l = LayoutState::new(&free_graph());
        l.drag_start(0, [0.0, 0.0]);
        // Sweep past `b`, pushing it, and drop far away.
        for y in 0..60 {
            l.drag_move([0.0, y as f32 * 8.0]);
            l.step(1.0 / 60.0);
        }
        l.drag_end();
        run_to_sleep(&mut l);
        assert_eq!(l.positions()[1], [0.0, 4.0 * CELL_H]);
        assert_eq!(l.changed_anchors().len(), 1);
    }

    #[test]
    fn a_dated_node_only_moves_vertically() {
        let g = graph(&[("a", "date: 1900\n"), ("b", "date: 1950..1960\n")]);
        let mut l = LayoutState::new(&g);
        let x = l.positions()[1][0];
        l.drag_start(1, l.positions()[1]);
        l.drag_move([x + 500.0, 8.0 * CELL_H]);
        assert_eq!(l.positions()[1], [x, 8.0 * CELL_H]);
        l.step(1.0 / 60.0);
        assert_eq!(l.positions()[1][0], x);
        l.drag_end();
        run_to_sleep(&mut l);
        assert_eq!(l.positions()[1], [x, 8.0 * CELL_H]);
        assert_eq!(l.changed_anchors(), [(1, Position { x: None, y: 8 })]);
    }

    #[test]
    fn dragging_back_leaves_nothing_changed() {
        let mut l = LayoutState::new(&free_graph());
        drag(&mut l, 0, [400.0, 400.0]);
        drag(&mut l, 0, [3.0, -2.0]);
        assert!(l.changed_anchors().is_empty());
    }

    #[test]
    fn a_restored_layout_is_at_rest_at_once() {
        let g = free_graph();
        let mut dragged = LayoutState::new(&g);
        drag(&mut dragged, 0, [0.0, 3.0 * CELL_H]);
        let mut l = LayoutState::new(&g);
        l.restore(&dragged.changed_anchors());
        assert!(l.is_asleep());
        assert_eq!(l.positions(), dragged.positions());
        assert_eq!(l.changed_anchors(), dragged.changed_anchors());
    }

    #[test]
    fn a_saved_anchor_pushes_others_aside() {
        let mut l = LayoutState::new(&free_graph());
        // `c` was saved where `a` now is: the content changed since.
        l.restore(&[(2, at(0, 0)), (99, at(0, 0))]);
        assert_eq!(l.positions()[2], [0.0, 0.0]);
        assert_ne!(l.positions()[0], [0.0, 0.0]);
        assert_eq!(l.changed_anchors().len(), 2);
    }

    #[test]
    fn a_saved_x_does_not_move_a_dated_node() {
        let g = graph(&[("a", "date: 1900\n")]);
        let mut l = LayoutState::new(&g);
        let x = l.positions()[0][0];
        l.restore(&[(0, at(50, 6))]);
        assert_eq!(l.positions()[0], [x, 6.0 * CELL_H]);
    }

    #[test]
    fn settle_now_skips_the_glide() {
        let mut l = LayoutState::new(&free_graph());
        l.drag_start(0, [0.0, 0.0]);
        l.drag_move([0.0, 3.0 * CELL_H]);
        l.step(0.2);
        l.settle_now(); // held: nothing happens
        assert!(!l.is_asleep());
        l.drag_end();
        assert!(!l.is_asleep());
        l.settle_now();
        assert!(l.is_asleep());
        assert_eq!(l.positions()[0], [0.0, 3.0 * CELL_H]);
        assert_eq!(l.positions()[1], [0.0, 5.0 * CELL_H]);
        l.reset();
        l.settle_now();
        assert_eq!(l.positions()[1], [0.0, 4.0 * CELL_H]);
        assert!(l.changed_anchors().is_empty());
    }

    #[test]
    fn reset_glides_back() {
        let g = free_graph();
        let mut l = LayoutState::new(&g);
        let opened = l.positions().to_vec();
        drag(&mut l, 0, [0.0, 3.0 * CELL_H]);
        l.reset();
        assert!(!l.is_asleep());
        assert!(l.changed_anchors().is_empty());
        run_to_sleep(&mut l);
        assert_eq!(l.positions(), opened);
    }

    #[test]
    fn file_changes_cover_everything_the_files_do_not_say() {
        let g = graph(&[
            ("a", "position: { x: 0, y: 0 }\n"),
            // Written on top of `a`: moved by the settle pass.
            ("b", "position: { x: 0, y: 0 }\n"),
            ("auto", ""),
            ("row-only", "position: { y: 20 }\n"),
            ("kept", "position: [30, 0]\n"),
        ]);
        let l = LayoutState::new(&g);
        assert!(l.changed_anchors().is_empty());
        let ids: Vec<&str> = l.file_changes(&g).iter().map(|&(i, _)| g.nodes[i].id.as_str()).collect();
        assert_eq!(ids, ["auto", "b", "row-only"]);
    }

    #[test]
    fn stray_calls_are_ignored() {
        let mut l = LayoutState::new(&free_graph());
        l.drag_move([1.0, 1.0]);
        l.drag_end();
        l.drag_start(99, [0.0, 0.0]);
        assert!(l.is_asleep() && l.held().is_none());
        l.drag_start(0, [0.0, 0.0]);
        l.drag_move([f32::NAN, 0.0]);
        assert_eq!(l.positions()[0], [0.0, 0.0]);
    }
}
