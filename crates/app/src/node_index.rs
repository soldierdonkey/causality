//! The sidebar's index: every node as a plain list entry, in reading order.
//! This module is the data and the ordering (pure, so it tests natively);
//! `sidebar.rs` draws it and handles the keyboard.
//! See `docs/features/sidebar.md`.

use std::cmp::Ordering;

use cg_content_model::{Graph, Kind};

/// One line of the index.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Index into `Graph::nodes`.
    pub node: usize,
    pub id: String,
    pub title: String,
    /// The date in readable form, if the node has one.
    pub date: Option<String>,
    pub category: Option<String>,
    /// The node's resolved `#rrggbb`.
    pub color: String,
    pub minor: bool,
}

/// The entries in reading order. In a dated graph: dated nodes by date (a
/// range sorts by its start), then undated nodes alphabetically, and nodes on
/// the same date by title. In free mode: alphabetical.
pub fn entries(graph: &Graph) -> Vec<Entry> {
    let mut order: Vec<usize> = (0..graph.nodes.len()).collect();
    order.sort_by(|&a, &b| compare(graph, a, b));
    order
        .into_iter()
        .map(|i| {
            let n = &graph.nodes[i];
            Entry {
                node: i,
                id: n.id.clone(),
                title: n.title.clone(),
                date: n.date.as_ref().map(|d| d.display()),
                category: n.category.clone(),
                color: n.color.clone(),
                minor: n.kind == Kind::Minor,
            }
        })
        .collect()
}

fn compare(graph: &Graph, a: usize, b: usize) -> Ordering {
    let (x, y) = (&graph.nodes[a], &graph.nodes[b]);
    let by_title = || {
        x.title.to_lowercase().cmp(&y.title.to_lowercase()).then_with(|| x.title.cmp(&y.title)).then_with(|| x.id.cmp(&y.id))
    };
    match (&x.date, &y.date) {
        (Some(p), Some(q)) => p.start.cmp(&q.start).then_with(by_title),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => by_title(),
    }
}

/// Whether an entry's title contains `query`, ignoring case. An empty query matches everything.
pub fn matches_search(title: &str, query: &str) -> bool {
    let query = query.trim();
    query.is_empty() || title.to_lowercase().contains(&query.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(nodes: &[(&str, &str)]) -> Graph {
        let mut files = vec![("overview.md".to_string(), "---\ntitle: T\n---\n".to_string())];
        for (id, front) in nodes {
            files.push((format!("nodes/{id}.md"), format!("---\n{front}\n---\n")));
        }
        let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
        let (graph, diags) = cg_content_model::parse_graph("t", &files, &[]);
        graph.unwrap_or_else(|| panic!("{diags:?}"))
    }

    fn titles(g: &Graph) -> Vec<String> {
        entries(g).into_iter().map(|e| e.title).collect()
    }

    #[test]
    fn a_dated_graph_goes_by_date_then_undated_alphabetically() {
        let g = graph(&[
            ("late", "title: Late\ndate: 1950"),
            ("range", "title: Range\ndate: 1910..1990"),
            ("zed", "title: Zed"),
            ("early", "title: Early\ndate: 1900-05-01"),
            ("apple", "title: apple"),
            ("same-b", "title: Same B\ndate: 1920"),
            ("same-a", "title: Same A\ndate: 1920"),
        ]);
        // A range sorts by its start; ties on a date by title; undated last, ignoring case.
        assert_eq!(titles(&g), ["Early", "Range", "Same A", "Same B", "Late", "apple", "Zed"]);
    }

    #[test]
    fn a_free_graph_is_alphabetical() {
        let g = graph(&[("b", "title: banana"), ("a", "title: Cherry"), ("c", "title: Apple"), ("d", "title: apple")]);
        assert_eq!(titles(&g), ["Apple", "apple", "banana", "Cherry"]);
    }

    #[test]
    fn entries_carry_what_the_list_shows() {
        let g = graph(&[("a", "title: A\nkind: minor\ndate: 1919-06-28\ncolor: \"#102030\"")]);
        let e = &entries(&g)[0];
        assert_eq!((e.node, e.id.as_str(), e.date.as_deref(), e.color.as_str(), e.minor), (0, "a", Some("28 Jun 1919"), "#102030", true));
    }

    #[test]
    fn search_ignores_case_and_surrounding_space() {
        assert!(matches_search("Treaty of Versailles", "  VERS "));
        assert!(matches_search("anything", ""));
        assert!(!matches_search("Treaty", "peace"));
    }
}
