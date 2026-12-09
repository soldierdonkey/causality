//! Date → x: the linear mapping of a timeline-mode graph, its automatic
//! scale, and the whiskers of ranged nodes.

use cg_content_model::Graph;

use crate::{NODE_W, TOTAL_WIDTH_MAX, TOTAL_WIDTH_MIN, WINDOW_FRACTION};

pub(crate) const DAYS_PER_YEAR: f64 = 365.2425;

/// The linear date → x mapping of a timeline-mode graph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    /// The day number (fractional, as in `HistDate::midpoint`) at x = 0.
    pub origin_day: f64,
    /// World units per day.
    pub units_per_day: f64,
}

impl Timeline {
    /// World x of a fractional day number.
    pub fn x_of_day(&self, day: f64) -> f32 {
        ((day - self.origin_day) * self.units_per_day) as f32
    }

    /// Fractional day number at world x.
    pub fn day_of_x(&self, x: f32) -> f64 {
        f64::from(x) / self.units_per_day + self.origin_day
    }
}

/// The bar behind a node whose date is a range: `|----[node]----|`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whisker {
    /// Index into `Graph::nodes`.
    pub node: usize,
    /// World x of the start of the first day, and of the end of the last day.
    pub x0: f32,
    pub x1: f32,
}

/// The automatic scale, with the middle of the date span at x = 0. `None` if
/// no node has a date.
///
/// A window of `WINDOW_FRACTION` of the span slides over the nodes'
/// midpoints. The scale gives the densest window one node width per node,
/// rounded **down** to a 1–2–5 step of units per year, so that adding a node
/// rarely changes it. The width of the whole span is then kept between
/// `TOTAL_WIDTH_MIN` and `TOTAL_WIDTH_MAX` node widths.
pub(crate) fn timeline_for(graph: &Graph) -> Option<Timeline> {
    let dates: Vec<_> = graph.nodes.iter().filter_map(|n| n.date.as_ref()).collect();
    let first = dates.iter().map(|d| d.start).min()? as f64;
    let last = (dates.iter().map(|d| d.end).max()? + 1) as f64;
    let span_years = (last - first).max(1.0) / DAYS_PER_YEAR;

    let mut mids: Vec<f64> = dates.iter().map(|d| d.midpoint()).collect();
    mids.sort_by(f64::total_cmp);
    let window_days = (last - first).max(1.0) * WINDOW_FRACTION;
    let mut end = 0;
    let mut densest = 1;
    for (start, &mid) in mids.iter().enumerate() {
        while end < mids.len() && mids[end] - mid <= window_days {
            end += 1;
        }
        densest = densest.max(end - start);
    }

    let wanted = densest as f64 * f64::from(NODE_W) / (span_years * WINDOW_FRACTION);
    let node_w = f64::from(NODE_W);
    let units_per_year =
        step_down(wanted).clamp(TOTAL_WIDTH_MIN * node_w / span_years, TOTAL_WIDTH_MAX * node_w / span_years);
    Some(Timeline { origin_day: (first + last) / 2.0, units_per_day: units_per_year / DAYS_PER_YEAR })
}

/// The largest of 1, 2 or 5 × a power of ten that is at most `v` (`v > 0`).
fn step_down(v: f64) -> f64 {
    let power = 10f64.powf(v.log10().floor());
    // A little slack, so that an exact step isn't lost to rounding.
    let m = v / power * (1.0 + 1e-9);
    let step = if m >= 10.0 {
        10.0
    } else if m >= 5.0 {
        5.0
    } else if m >= 2.0 {
        2.0
    } else {
        1.0
    };
    step * power
}

/// One whisker per node whose date is a range, in node order.
pub(crate) fn whiskers_for(graph: &Graph, timeline: Timeline) -> Vec<Whisker> {
    graph
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let d = n.date.as_ref().filter(|d| d.is_range())?;
            Some(Whisker { node: i, x0: timeline.x_of_day(d.start as f64), x1: timeline.x_of_day((d.end + 1) as f64) })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::graph;

    fn units_per_year(nodes: &[(&str, &str)]) -> f64 {
        timeline_for(&graph(nodes)).unwrap().units_per_day * DAYS_PER_YEAR
    }

    /// Width of the whole date span, in node widths.
    fn total_widths(nodes: &[(&str, &str)]) -> f64 {
        let g = graph(nodes);
        let t = timeline_for(&g).unwrap();
        let first = g.nodes.iter().filter_map(|n| n.date.as_ref()).map(|d| d.start).min().unwrap();
        let last = g.nodes.iter().filter_map(|n| n.date.as_ref()).map(|d| d.end + 1).max().unwrap();
        (last - first) as f64 * t.units_per_day / f64::from(NODE_W)
    }

    #[test]
    fn steps_are_one_two_five() {
        for (v, want) in [(1.0, 1.0), (1.99, 1.0), (2.0, 2.0), (4.99, 2.0), (5.0, 5.0), (9.99, 5.0), (10.0, 10.0)] {
            assert_eq!(step_down(v), want, "{v}");
        }
        assert_eq!(step_down(0.37), 0.2);
        assert_eq!(step_down(7300.0), 5000.0);
    }

    #[test]
    fn the_busiest_window_sets_the_scale() {
        // A century with four events in one year: the window (10 years) holds
        // 4 nodes, so 4 × 160 / 10 = 64 units a year, rounded down to 50.
        let nodes = [
            ("a", "date: 1900\n"),
            ("b", "date: 1950-01\n"),
            ("c", "date: 1950-03\n"),
            ("d", "date: 1950-05\n"),
            ("e", "date: 1950-07\n"),
            ("f", "date: 1999\n"),
        ];
        assert!((units_per_year(&nodes) - 50.0).abs() < 1e-9);
        // One more node elsewhere doesn't change the scale.
        let mut more = nodes.to_vec();
        more.push(("g", "date: 1975\n"));
        assert!((units_per_year(&more) - 50.0).abs() < 1e-9);
    }

    #[test]
    fn total_width_is_clamped() {
        // One day: far too narrow without the clamp.
        assert!((total_widths(&[("a", "date: 1919-06-28\n")]) - TOTAL_WIDTH_MIN).abs() < 1e-6);
        // 200 events on one day of a millennium would be over a thousand node widths.
        let ids: Vec<String> = (0..200).map(|i| format!("n{i}")).collect();
        let mut nodes: Vec<(&str, &str)> = ids.iter().map(|id| (id.as_str(), "date: 1500-05-05\n")).collect();
        nodes.push(("first", "date: 1000\n"));
        nodes.push(("last", "date: 2000\n"));
        assert!((total_widths(&nodes) - TOTAL_WIDTH_MAX).abs() < 1e-6);
    }

    #[test]
    fn millennia_get_a_fractional_scale() {
        let nodes = [("a", "date: -3000\n"), ("b", "date: 1\n"), ("c", "date: 2000\n")];
        let widths = total_widths(&nodes);
        assert!((TOTAL_WIDTH_MIN..=TOTAL_WIDTH_MAX).contains(&(widths + 1e-6)), "{widths}");
        assert!(units_per_year(&nodes) < 1.0);
    }
}
