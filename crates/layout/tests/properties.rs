//! Property tests on random graphs, including the shape `cg stress` makes:
//! whatever the content and however it is dragged, nothing overlaps at rest,
//! dated nodes stay on their date, nothing becomes NaN and the layout always
//! falls asleep.

use std::fmt::Write as _;

use cg_content_model::{Graph, parse_graph};
use cg_layout::{LayoutState, overlaps};

/// SplitMix64, so every failure can be reproduced from its seed.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n
    }

    fn percent(&mut self, p: u64) -> bool {
        self.below(100) < p
    }

    fn between(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo) as u64 + 1) as i64
    }
}

/// How a random graph is shaped.
struct Shape {
    nodes: u64,
    /// Percent of nodes with a date.
    dated: u64,
    /// Percent of nodes with a written position.
    positioned: u64,
    /// Written rows and columns are drawn from `0..spread`, so a small spread
    /// gives many overlaps.
    spread: i64,
    first_year: i64,
    years: i64,
}

fn graph(rng: &mut Rng, shape: &Shape) -> Graph {
    let mut files = vec![("overview.md".to_string(), "---\ntitle: T\n---\n".to_string())];
    for i in 0..shape.nodes {
        let mut front = format!("title: n{i}\n");
        if rng.percent(shape.dated) {
            let year = shape.first_year + rng.below(shape.years as u64) as i64;
            if rng.percent(15) {
                let _ = writeln!(front, "date: {year}..{}", year + rng.between(1, 30));
            } else {
                let _ = writeln!(front, "date: {year}-{:02}", rng.between(1, 12));
            }
        }
        if rng.percent(shape.positioned) {
            let y = rng.between(0, shape.spread);
            if rng.percent(50) {
                let _ = writeln!(front, "position: {{ y: {y} }}");
            } else {
                let _ = writeln!(front, "position: {{ x: {}, y: {y} }}", rng.between(0, shape.spread));
            }
        }
        // Edges in any direction, so there are cycles.
        let targets: Vec<u64> = (0..rng.below(3)).map(|_| rng.below(shape.nodes)).filter(|&t| t != i).collect();
        if !targets.is_empty() {
            front.push_str("leads_to:\n");
            for (k, t) in targets.iter().enumerate() {
                if !targets[..k].contains(t) {
                    let _ = writeln!(front, "  - target: n{t}");
                }
            }
        }
        files.push((format!("nodes/n{i}.md"), format!("---\n{front}---\n")));
    }
    let refs: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    let (graph, diags) = parse_graph("t", &refs, &[]);
    graph.unwrap_or_else(|| panic!("{diags:?}"))
}

/// Dated nodes are exactly on their date, and every coordinate is finite.
fn check_positions(g: &Graph, l: &LayoutState, context: &str) {
    for (i, (node, p)) in g.nodes.iter().zip(l.positions()).enumerate() {
        assert!(p[0].is_finite() && p[1].is_finite(), "{context}: node {i} is at {p:?}");
        if let (Some(t), Some(d)) = (l.timeline(), &node.date) {
            assert_eq!(p[0], t.x_of_day(d.midpoint()), "{context}: node {i} left its date");
        }
    }
}

fn check_at_rest(g: &Graph, l: &LayoutState, context: &str) {
    check_positions(g, l, context);
    assert!(l.is_asleep(), "{context}: awake");
    let p = l.positions();
    for i in 0..p.len() {
        for j in 0..i {
            assert!(!overlaps(p[i], p[j]), "{context}: nodes {j} and {i} overlap at {:?} and {:?}", p[j], p[i]);
        }
    }
}

/// Steps until asleep, within 30 simulated seconds.
fn run_to_sleep(g: &Graph, l: &mut LayoutState, context: &str) {
    for _ in 0..1800 {
        l.step(1.0 / 60.0);
        check_positions(g, l, context);
        if l.is_asleep() {
            return;
        }
    }
    panic!("{context}: still awake after 30 s");
}

/// Writing the file changes into the files must reopen as the same layout,
/// with nothing left to change.
fn check_freeze(g: &Graph, l: &LayoutState, context: &str) {
    let mut frozen = g.clone();
    for (i, p) in l.file_changes(g) {
        frozen.nodes[i].position = Some(p);
    }
    let reopened = LayoutState::new(&frozen);
    assert_eq!(reopened.positions(), l.positions(), "{context}: the frozen layout differs");
    assert!(reopened.file_changes(&frozen).is_empty(), "{context}");
}

/// Opens the graph, then drags random nodes around, often onto each other.
fn exercise(seed: u64, shape: Shape, drags: usize) {
    let mut rng = Rng(seed);
    let g = graph(&mut rng, &shape);
    let mut l = LayoutState::new(&g);
    check_at_rest(&g, &l, &format!("seed {seed}, on load"));
    assert!(l.changed_anchors().is_empty());
    check_freeze(&g, &l, &format!("seed {seed}, on load"));

    for drag in 0..drags {
        let context = format!("seed {seed}, drag {drag}");
        let node = rng.below(g.nodes.len() as u64) as usize;
        let from = l.positions()[node];
        // Onto another node half the time, else somewhere nearby.
        let target = if rng.percent(50) {
            l.positions()[rng.below(g.nodes.len() as u64) as usize]
        } else {
            [from[0] + rng.between(-400, 400) as f32, from[1] + rng.between(-300, 300) as f32]
        };
        l.drag_start(node, from);
        let frames = rng.between(1, 40);
        for f in 1..=frames {
            let t = f as f32 / frames as f32;
            l.drag_move([from[0] + (target[0] - from[0]) * t, from[1] + (target[1] - from[1]) * t]);
            l.step(1.0 / 60.0);
            check_positions(&g, &l, &context);
        }
        // Some drags are held still until everything under them rests.
        if rng.percent(20) {
            run_to_sleep(&g, &mut l, &format!("{context}, held"));
        }
        let released_at = l.positions()[node];
        l.drag_end();
        // Some are interrupted by the next drag before they come to rest.
        if rng.percent(30) {
            l.step(1.0 / 60.0);
            continue;
        }
        run_to_sleep(&g, &mut l, &context);
        check_at_rest(&g, &l, &context);
        check_freeze(&g, &l, &context);
        // The dropped node won: it is in the cell where it was released.
        let p = l.positions()[node];
        assert!((p[0] - released_at[0]).abs() <= 20.01 && (p[1] - released_at[1]).abs() <= 14.01, "{context}: {released_at:?} → {p:?}");
    }
}

#[test]
fn small_crowded_graphs() {
    for seed in 0..40 {
        exercise(seed, Shape { nodes: 12, dated: 60, positioned: 70, spread: 6, first_year: 1900, years: 20 }, 25);
    }
}

#[test]
fn free_mode_graphs() {
    for seed in 100..130 {
        exercise(seed, Shape { nodes: 25, dated: 0, positioned: 60, spread: 12, first_year: 0, years: 1 }, 20);
    }
}

#[test]
fn the_stress_shape() {
    for seed in 200..204 {
        exercise(seed, Shape { nodes: 200, dated: 100, positioned: 75, spread: 23, first_year: 1800, years: 200 }, 12);
    }
}

#[test]
fn spans_of_millennia_and_of_one_month() {
    exercise(300, Shape { nodes: 30, dated: 90, positioned: 50, spread: 10, first_year: 1, years: 2000 }, 15);
    exercise(301, Shape { nodes: 30, dated: 100, positioned: 50, spread: 10, first_year: 1914, years: 1 }, 15);
}
