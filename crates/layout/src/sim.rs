//! The physics: each body is pulled to its anchor by a spring, and while a
//! node is held, footprints push each other apart.
//!
//! Collisions act **only while a node is held**. Anchors never overlap, so
//! once it is released the springs alone bring every body to a clean rest.
//! With collisions still on, a body could wedge against a neighbour on the way
//! to its anchor (dated nodes only move vertically) and stay overlapping.

use std::collections::HashMap;

use crate::{ANCHOR_K, DAMPING, DT, LayoutState, MAX_FRAME, NODE_H, NODE_W, PUSH_K, SLEEP_ENERGY, SNAP_DISTANCE};

impl LayoutState {
    /// Advances the simulation by `seconds`, in fixed steps of `DT`. Returns
    /// whether any position may have changed: false while asleep.
    pub fn step(&mut self, seconds: f32) -> bool {
        if self.asleep {
            return false;
        }
        // A long pause (a hidden tab) must not become thousands of steps.
        self.pending += seconds.clamp(0.0, MAX_FRAME);
        while self.pending >= DT && !self.asleep {
            self.pending -= DT;
            self.substep();
        }
        true
    }

    /// Whether everything is at rest, so there is nothing to redraw.
    pub fn is_asleep(&self) -> bool {
        self.asleep
    }

    pub(crate) fn wake(&mut self) {
        if self.asleep {
            self.asleep = false;
            self.pending = 0.0;
        }
    }

    fn substep(&mut self) {
        let mut force: Vec<[f32; 2]> = self
            .anchors
            .iter()
            .zip(&self.positions)
            .map(|(a, p)| [ANCHOR_K * (a[0] - p[0]), ANCHOR_K * (a[1] - p[1])])
            .collect();
        if self.held.is_some() {
            self.push_apart(&mut force);
        }
        let held = self.held.map(|h| h.node);
        let mut energy = 0.0;
        for (i, f) in force.iter().enumerate() {
            if held == Some(i) {
                continue;
            }
            let v = &mut self.velocities[i];
            for axis in 0..2 {
                // Damping is applied implicitly, so it can never reverse a velocity.
                v[axis] = (v[axis] + f[axis] * DT) / (1.0 + DAMPING * DT);
            }
            if self.x_locked[i] {
                v[0] = 0.0;
            }
            self.positions[i][0] += v[0] * DT;
            self.positions[i][1] += v[1] * DT;
            energy += 0.5 * (v[0] * v[0] + v[1] * v[1]);
        }
        if energy < SLEEP_ENERGY && (held.is_some() || self.all_home()) {
            if held.is_none() {
                self.positions.clone_from(&self.anchors);
            }
            self.velocities.fill([0.0; 2]);
            self.asleep = true;
        }
    }

    fn all_home(&self) -> bool {
        self.positions
            .iter()
            .zip(&self.anchors)
            .all(|(p, a)| (p[0] - a[0]).abs() < SNAP_DISTANCE && (p[1] - a[1]).abs() < SNAP_DISTANCE)
    }

    /// Adds a force to every pair of overlapping footprints, along the axis
    /// where they overlap least. Dated nodes are only pushed vertically.
    fn push_apart(&self, force: &mut [[f32; 2]]) {
        // A spatial hash with footprint-sized cells: a body can only touch
        // bodies in its own cell and the eight around it.
        let cell = |p: [f32; 2]| ((p[0] / NODE_W).floor() as i64, (p[1] / NODE_H).floor() as i64);
        let mut hash: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (i, &p) in self.positions.iter().enumerate() {
            hash.entry(cell(p)).or_default().push(i);
        }
        for (i, &a) in self.positions.iter().enumerate() {
            let (cx, cy) = cell(a);
            for key in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (cx.saturating_add(dx), cy.saturating_add(dy)))) {
                for &j in hash.get(&key).into_iter().flatten().filter(|&&j| j > i) {
                    let b = self.positions[j];
                    let d = [b[0] - a[0], b[1] - a[1]];
                    let depth = [NODE_W - d[0].abs(), NODE_H - d[1].abs()];
                    if depth[0] <= 0.0 || depth[1] <= 0.0 {
                        continue;
                    }
                    let both_locked = self.x_locked[i] && self.x_locked[j];
                    let axis = usize::from(both_locked || depth[1] <= depth[0]);
                    let f = PUSH_K * depth[axis] * if d[axis] < 0.0 { -1.0 } else { 1.0 };
                    // A locked x drops its share in `substep`.
                    force[i][axis] -= f;
                    force[j][axis] += f;
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::tests::graph;
    use crate::{Held, LayoutState, overlaps};

    /// Steps until asleep; panics if that takes more than 20 simulated seconds.
    pub(crate) fn run_to_sleep(l: &mut LayoutState) {
        for _ in 0..1200 {
            l.step(1.0 / 60.0);
            assert!(l.positions().iter().flatten().all(|v| v.is_finite()), "not finite: {:?}", l.positions());
            if l.is_asleep() {
                return;
            }
        }
        panic!("still awake after 20 s: {:?}", l.positions());
    }

    fn two_rows() -> LayoutState {
        let g = graph(&[("a", "position: { x: 0, y: 0 }\n"), ("b", "position: { x: 0, y: 4 }\n")]);
        LayoutState::new(&g)
    }

    #[test]
    fn starts_at_rest() {
        let mut l = two_rows();
        assert!(l.is_asleep());
        assert!(!l.step(1.0));
        assert_eq!(l.positions(), l.anchors);
    }

    #[test]
    fn springs_bring_a_body_home() {
        let mut l = two_rows();
        l.positions[0] = [300.0, -200.0];
        l.wake();
        run_to_sleep(&mut l);
        assert_eq!(l.positions(), l.anchors);
    }

    #[test]
    fn bodies_pass_each_other_when_nothing_is_held() {
        // Swapped places: with collisions on they would wedge.
        let mut l = two_rows();
        l.positions.swap(0, 1);
        l.wake();
        run_to_sleep(&mut l);
        assert_eq!(l.positions(), l.anchors);
    }

    #[test]
    fn a_held_node_pushes_others_out_of_its_way() {
        let mut l = two_rows();
        // Hold `a` just above `b`.
        l.held = Some(Held { node: 0, offset: [0.0, 0.0] });
        l.positions[0] = [0.0, l.anchors[1][1] - 30.0];
        l.wake();
        run_to_sleep(&mut l);
        let (a, b) = (l.positions()[0], l.positions()[1]);
        // b gave way downward; a force balance leaves a little overlap.
        assert!(b[1] > l.anchors[1][1] + 15.0, "{b:?}");
        assert_eq!(b[0], 0.0);
        assert!(!overlaps(a, [b[0], b[1] + 6.0]), "{a:?} {b:?}");
    }

    #[test]
    fn dated_nodes_are_only_pushed_vertically() {
        let g = graph(&[("a", "date: 1900\nposition: { y: 0 }\n"), ("b", "date: 1900\nposition: { y: 4 }\n")]);
        let mut l = LayoutState::new(&g);
        let x = l.positions()[1][0];
        l.held = Some(Held { node: 0, offset: [0.0, 0.0] });
        l.positions[0] = [l.anchors[0][0], l.anchors[1][1] - 20.0];
        l.wake();
        run_to_sleep(&mut l);
        assert_eq!(l.positions()[1][0], x);
        assert!(l.positions()[1][1] > l.anchors[1][1]);
    }

    #[test]
    fn a_long_pause_is_not_a_huge_step() {
        let mut l = two_rows();
        l.positions[0] = [1000.0, 0.0];
        l.wake();
        l.step(3600.0);
        assert!(l.positions()[0][0] > 0.0, "{:?}", l.positions());
    }
}
