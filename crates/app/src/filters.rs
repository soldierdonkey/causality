//! Filter state, and what it greys. Pure data, so it tests natively: the
//! sidebar's controls ([`crate::sidebar`]) edit a [`Filter`], and
//! [`Filter::apply`] sets `greyed` on the `Scene`'s nodes and edges. Greyed
//! items stay where they are and stay clickable. See `docs/features/filters.md`.

use std::collections::BTreeSet;

use cg_content_model::{Graph, Kind, Node};
use cg_content_model::date::{MONTHS, civil_from_days, format_year};
use cg_renderer::{Scene, Strength};

/// Which nodes and edges stand out. All active criteria must match.
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    /// Categories switched off. A category that isn't listed is on.
    pub off_categories: BTreeSet<String>,
    /// Nodes with no category match while this is on.
    pub uncategorized: bool,
    pub major: bool,
    pub minor: bool,
    /// The selected stretch of the timeline, in day numbers, ends included.
    /// `None` is the whole span. Undated nodes always match.
    pub range: Option<(i64, i64)>,
    /// Edges weaker than this are greyed.
    pub min_strength: Strength,
}

impl Default for Filter {
    fn default() -> Self {
        Filter {
            off_categories: BTreeSet::new(),
            uncategorized: true,
            major: true,
            minor: true,
            range: None,
            min_strength: Strength::Weak,
        }
    }
}

fn rank(s: Strength) -> u8 {
    match s {
        Strength::Weak => 0,
        Strength::Moderate => 1,
        Strength::Strong => 2,
    }
}

impl Filter {
    /// Whether every criterion is at its default, so nothing is greyed.
    pub fn is_default(&self) -> bool {
        *self == Filter::default()
    }

    /// Whether the category is switched on.
    pub fn category_on(&self, category: Option<&str>) -> bool {
        match category {
            Some(c) => !self.off_categories.contains(c),
            None => self.uncategorized,
        }
    }

    /// Switches a category on or off, `None` being "uncategorized".
    pub fn toggle_category(&mut self, category: Option<&str>) {
        match category {
            Some(c) => {
                if !self.off_categories.remove(c) {
                    self.off_categories.insert(c.to_string());
                }
            }
            None => self.uncategorized = !self.uncategorized,
        }
    }

    /// Selects `lo..=hi` of a timeline that spans `span`; the whole span is stored as `None`.
    pub fn set_range(&mut self, lo: i64, hi: i64, span: (i64, i64)) {
        let (lo, hi) = (lo.min(hi).max(span.0), lo.max(hi).min(span.1));
        self.range = (lo > span.0 || hi < span.1).then_some((lo, hi));
    }

    /// Whether a node stands out: its category and kind are on, and any part
    /// of its date falls inside the selected range (an undated node has none
    /// to leave out).
    pub fn matches(&self, node: &Node) -> bool {
        let kind = match node.kind {
            Kind::Major => self.major,
            Kind::Minor => self.minor,
        };
        let inside = match (self.range, &node.date) {
            (Some((lo, hi)), Some(date)) => date.start <= hi && date.end >= lo,
            _ => true,
        };
        kind && inside && self.category_on(node.category.as_deref())
    }

    /// Whether an edge of this strength is too weak. (The renderer also greys
    /// an edge whose end is greyed.)
    pub fn edge_greyed(&self, strength: Strength) -> bool {
        rank(strength) < rank(self.min_strength)
    }

    /// Sets `greyed` on the scene's nodes and edges.
    pub fn apply(&self, graph: &Graph, scene: &mut Scene) {
        for (node, source) in scene.nodes.iter_mut().zip(&graph.nodes) {
            node.greyed = !self.matches(source);
        }
        for edge in &mut scene.edges {
            edge.greyed = self.edge_greyed(edge.strength);
        }
    }
}

/// The earliest start and the latest end among the graph's dated nodes, in
/// day numbers; `None` in a graph with no dates.
pub fn date_span(graph: &Graph) -> Option<(i64, i64)> {
    let dates = graph.nodes.iter().filter_map(|n| n.date.as_ref());
    dates.fold(None, |span, d| match span {
        None => Some((d.start, d.end)),
        Some((lo, hi)) => Some((lo.min(d.start), hi.max(d.end))),
    })
}

/// A day as the slider's label shows it: "Jun 1914", "Mar 44 BCE".
pub fn month_label(day: i64) -> String {
    let (year, month, _) = civil_from_days(day);
    format!("{} {}", MONTHS[month as usize - 1], format_year(year))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene;
    use cg_layout::LayoutState;

    fn graph() -> Graph {
        let files = [
            ("overview.md", "---\ntitle: T\ncategories:\n  political: \"#b03a2e\"\n  economic: \"#2e86c1\"\n---\n"),
            ("nodes/a.md", "---\ntitle: A\ndate: 1900\ncategory: political\nleads_to:\n  - target: b\n    strength: weak\n  - target: c\n    strength: strong\n---\n"),
            ("nodes/b.md", "---\ntitle: B\nkind: minor\ndate: 1910-05..1920\ncategory: economic\nleads_to: [{ target: d }]\n---\n"),
            ("nodes/c.md", "---\ntitle: C\ndate: 1930\n---\n"),
            ("nodes/d.md", "---\ntitle: D\ncategory: political\n---\n"),
        ];
        let (graph, diags) = cg_content_model::parse_graph("t", &files, &[]);
        graph.unwrap_or_else(|| panic!("{diags:?}"))
    }

    fn greyed(graph: &Graph, filter: &Filter) -> Vec<bool> {
        let mut s = scene::build(graph, &LayoutState::new(graph));
        filter.apply(graph, &mut s);
        s.nodes.iter().map(|n| n.greyed).collect()
    }

    #[test]
    fn the_default_greys_nothing() {
        let g = graph();
        assert!(Filter::default().is_default());
        assert_eq!(greyed(&g, &Filter::default()), [false; 4]);
    }

    #[test]
    fn categories_and_kinds() {
        let g = graph();
        let mut f = Filter::default();
        f.toggle_category(Some("political"));
        assert!(!f.is_default());
        assert_eq!(greyed(&g, &f), [true, false, false, true]);
        // Nodes with no category follow "uncategorized".
        f.toggle_category(None);
        assert_eq!(greyed(&g, &f), [true, false, true, true]);
        f.toggle_category(Some("political"));
        f.toggle_category(None);
        assert!(f.is_default());

        f.minor = false;
        assert_eq!(greyed(&g, &f), [false, true, false, false]);
        f.major = false;
        f.minor = true;
        assert_eq!(greyed(&g, &f), [true, false, true, true]);
    }

    #[test]
    fn the_date_range_uses_the_overlap_rule() {
        let g = graph();
        let span = date_span(&g).unwrap();
        let day = |y, m| cg_content_model::date::days_from_civil(y, m, 1);
        let mut f = Filter::default();

        // 1905–1915 overlaps B's range (1910-05..1920) but not A (1900) or C (1930); D is undated.
        f.set_range(day(1905, 1), day(1915, 1), span);
        assert_eq!(greyed(&g, &f), [true, false, true, false]);
        // The range ends exactly on a node's day: that node still matches.
        f.set_range(day(1890, 1), day(1900, 1), span);
        assert_eq!(greyed(&g, &f)[0], false);
        // Dragging to both ends of the span is no filter at all.
        f.set_range(span.0, span.1, span);
        assert_eq!(f.range, None);
        assert!(f.is_default());
        // The handles may cross: the selection is still the stretch between them.
        f.set_range(day(1915, 1), day(1905, 1), span);
        assert_eq!(f.range, Some((day(1905, 1), day(1915, 1))));
    }

    #[test]
    fn the_span_is_the_earliest_start_to_the_latest_end() {
        let g = graph();
        let (lo, hi) = date_span(&g).unwrap();
        assert_eq!(civil_from_days(lo).0, 1900);
        assert_eq!(civil_from_days(hi).0, 1930);
        assert_eq!(month_label(lo), "Jan 1900");
        assert_eq!(month_label(cg_content_model::date::days_from_civil(-43, 3, 15)), "Mar 44 BCE");
        let undated = [("overview.md", "---\ntitle: T\n---\n"), ("nodes/a.md", "---\ntitle: A\n---\n")];
        assert_eq!(date_span(&cg_content_model::parse_graph("t", &undated, &[]).0.unwrap()), None);
    }

    #[test]
    fn weak_edges_are_greyed_below_the_minimum() {
        let g = graph();
        let mut f = Filter::default();
        let edges = |f: &Filter| {
            let mut s = scene::build(&g, &LayoutState::new(&g));
            f.apply(&g, &mut s);
            s.edges.iter().map(|e| e.greyed).collect::<Vec<_>>()
        };
        // a→b weak, a→c strong, b→d moderate (in node order).
        assert_eq!(edges(&f), [false; 3]);
        f.min_strength = Strength::Moderate;
        assert_eq!(edges(&f), [true, false, false]);
        f.min_strength = Strength::Strong;
        assert_eq!(edges(&f), [true, false, true]);
        assert!(!f.is_default());
    }
}
