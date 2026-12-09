//! What the overlay shows for one node, as plain data: built from the
//! `Graph` here so it tests natively, drawn by `overlay.rs`.
//! See `docs/features/viewer.md`.

use std::cmp::Ordering;

use cg_content_model::{Graph, Kind};

use crate::markdown;

/// One node's overlay.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub title: String,
    /// The date in readable form ("28 Jun 1919"), if the node has one.
    pub date: Option<String>,
    pub category: Option<String>,
    /// The node's resolved `#rrggbb`: the category chip's dot and the panel's accent.
    pub color: String,
    pub minor: bool,
    pub body_html: String,
    /// Each source as inline HTML.
    pub sources: Vec<String>,
    /// A node with no body: the panel's height fits its content.
    pub short: bool,
    pub caused_by: Connections,
    pub led_to: Connections,
}

/// A footer list: the graph's heading for it (`relation`), and its items.
#[derive(Clone, Debug, PartialEq)]
pub struct Connections {
    pub heading: String,
    pub items: Vec<Connection>,
}

/// The node at the other end of an edge, and the edge's label.
#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    /// Its index in `Graph::nodes`, for navigating to it.
    pub node: usize,
    pub title: String,
    pub label: Option<String>,
}

/// The panel for `graph.nodes[index]`.
pub fn build(graph: &Graph, index: usize) -> Panel {
    let node = &graph.nodes[index];
    let title_of = |id: &str| graph.node(id).map(|n| n.title.clone());
    Panel {
        title: node.title.clone(),
        date: node.date.as_ref().map(|d| d.display()),
        category: node.category.clone(),
        color: node.color.clone(),
        minor: node.kind == Kind::Minor,
        body_html: markdown::render(&node.body_md, &title_of),
        sources: node.sources.iter().map(|s| markdown::render_inline(s, &title_of)).collect(),
        short: node.body_md.trim().is_empty(),
        caused_by: Connections {
            heading: format!("← {}", graph.overview.relation.incoming),
            items: connections(graph, graph.edges.iter().filter(|e| e.target == node.id).map(|e| (&e.source, &e.label))),
        },
        led_to: Connections {
            heading: format!("{} →", graph.overview.relation.outgoing),
            items: connections(graph, graph.edges.iter().filter(|e| e.source == node.id).map(|e| (&e.target, &e.label))),
        },
    }
}

/// The other nodes of some edges, earliest first; undated ones last, by title.
fn connections<'a>(graph: &Graph, ends: impl Iterator<Item = (&'a String, &'a Option<String>)>) -> Vec<Connection> {
    let mut items: Vec<(Option<f64>, Connection)> = ends
        .filter_map(|(id, label)| {
            let node = graph.nodes.iter().position(|n| &n.id == id)?;
            let other = &graph.nodes[node];
            let when = other.date.as_ref().map(|d| d.midpoint());
            Some((when, Connection { node, title: other.title.clone(), label: label.clone() }))
        })
        .collect();
    items.sort_by(|(a, x), (b, y)| match (a, b) {
        (Some(a), Some(b)) => a.total_cmp(b).then_with(|| x.title.cmp(&y.title)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => x.title.cmp(&y.title),
    });
    items.into_iter().map(|(_, c)| c).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph() -> Graph {
        let files = [
            ("overview.md", "---\ntitle: T\ncategories:\n  political: \"#b03a2e\"\nrelation:\n  incoming: Preceded by\n---\n"),
            (
                "nodes/a.md",
                "---\ntitle: A\ndate: 1919-06-28\ncategory: political\nsources:\n  - \"[S](https://example.org)\"\n  - Plain\nleads_to:\n  - target: z\n    label: Late\n  - target: b\n  - target: u2\n  - target: u1\n    label: Undated\n  - target: c\n---\n\nSee [[b]] and [[b|that]].\n",
            ),
            ("nodes/b.md", "---\ntitle: B\nkind: minor\ndate: 1920\ncaused_by: [{ target: a, label: x }]\n---\n"),
            ("nodes/c.md", "---\ntitle: C\ndate: 1910\n---\n"),
            ("nodes/u1.md", "---\ntitle: Undated 1\n---\n"),
            ("nodes/u2.md", "---\ntitle: Undated 0\n---\n"),
            ("nodes/z.md", "---\ntitle: Z\ndate: 1930\ncaused_by: [{ target: c }, { target: b }]\n---\n"),
        ];
        let (graph, diags) = cg_content_model::parse_graph("t", &files, &[]);
        graph.unwrap_or_else(|| panic!("{diags:?}"))
    }

    fn index(g: &Graph, id: &str) -> usize {
        g.nodes.iter().position(|n| n.id == id).unwrap()
    }

    #[test]
    fn header_body_and_sources() {
        let g = graph();
        let p = build(&g, index(&g, "a"));
        assert_eq!(p.title, "A");
        assert_eq!(p.date.as_deref(), Some("28 Jun 1919"));
        assert_eq!(p.category.as_deref(), Some("political"));
        assert!(!p.minor && !p.short);
        assert_eq!(
            p.body_html,
            "<p>See <a class=\"wiki-link\" href=\"#\" data-node=\"b\">B</a> and \
             <a class=\"wiki-link\" href=\"#\" data-node=\"b\">that</a>.</p>\n"
        );
        assert_eq!(p.sources[0], "<a href=\"https://example.org\" target=\"_blank\" rel=\"noopener\">S</a>");
        assert_eq!(p.sources[1], "Plain");
    }

    #[test]
    fn a_node_without_a_body_is_short() {
        let g = graph();
        let p = build(&g, index(&g, "b"));
        assert!(p.minor && p.short);
        assert_eq!(p.body_html, "");
        assert_eq!(p.date.as_deref(), Some("1920"));
    }

    #[test]
    fn connections_are_ordered_by_date_then_undated_by_title() {
        let g = graph();
        let p = build(&g, index(&g, "a"));
        let titles: Vec<&str> = p.led_to.items.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, ["C", "B", "Z", "Undated 0", "Undated 1"]);
        assert_eq!(p.led_to.items[2].label.as_deref(), Some("Late"));
        // Each item says which node it is, for the arrow buttons and links.
        assert_eq!(p.led_to.items[2].node, index(&g, "z"));
        assert_eq!(p.led_to.items[0].node, index(&g, "c"));
        assert_eq!(p.led_to.heading, "Led to →");
        assert!(p.caused_by.items.is_empty());
    }

    #[test]
    fn the_headings_follow_relation() {
        let g = graph();
        let p = build(&g, index(&g, "z"));
        assert_eq!(p.caused_by.heading, "← Preceded by");
        let titles: Vec<&str> = p.caused_by.items.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, ["C", "A", "B"]);
    }
}
