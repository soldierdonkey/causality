//! The parsed graph. `cg bundle` serializes `Graph` to JSON as is, and the app
//! deserializes it (docs/data-map.md#graph-bundle).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::date::HistDate;

/// Version of the bundle format. Bump it when `Graph` changes shape.
pub const BUNDLE_VERSION: u32 = 2;

/// Color of nodes with neither `category` nor `color`.
pub const NEUTRAL_GREY: &str = "#868c95";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    pub bundle_version: u32,
    /// The graph folder's name.
    pub id: String,
    pub overview: Overview,
    /// True if any node has a date (timeline mode); false is free mode.
    pub timeline: bool,
    /// Sorted by `source_path`.
    pub nodes: Vec<Node>,
    /// Merged from `leads_to` and `caused_by`, in node order.
    pub edges: Vec<Edge>,
}

impl Graph {
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Overview {
    pub title: String,
    pub thesis: Option<String>,
    pub root: Option<String>,
    /// Show the "Made with Causality." credit. `watermark: false` in `overview.md` turns it
    /// off. Absent from a bundle means on.
    #[serde(default = "default_watermark")]
    pub watermark: bool,
    /// Category name → `#rrggbb`, in the order the author wrote them.
    pub categories: IndexMap<String, String>,
    pub relation: Relation,
    pub body_md: String,
}

fn default_watermark() -> bool {
    true
}

/// Headings of the overlay's outgoing and incoming lists.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relation {
    pub outgoing: String,
    pub incoming: String,
}

impl Default for Relation {
    fn default() -> Self {
        Relation { outgoing: "Led to".into(), incoming: "Caused by".into() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub title: String,
    pub kind: Kind,
    pub date: Option<HistDate>,
    /// Resolved `#rrggbb`: from `color`, else the category, else [`NEUTRAL_GREY`].
    pub color: String,
    pub category: Option<String>,
    /// In grid cells. A dated node in timeline mode never has an `x`.
    pub position: Option<Position>,
    pub sources: Vec<String>,
    /// The Markdown below the header block, trimmed.
    pub body_md: String,
    /// Path relative to the graph folder: `nodes/treaty-of-versailles.md`.
    pub source_path: String,
    /// The header block between the `---` lines, byte for byte, for layout write-back.
    pub front_matter_raw: String,
    /// The file before and after `front_matter_raw`, byte for byte: the
    /// opening `---` line, and the closing one with everything below it.
    /// `body_md` can't stand in, as it is trimmed and `cg bundle` rewrites its
    /// image paths.
    pub source_head: String,
    pub source_tail: String,
}

impl Node {
    /// The node's file exactly as it was read.
    pub fn source_text(&self) -> String {
        format!("{}{}{}", self.source_head, self.front_matter_raw, self.source_tail)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Major,
    Minor,
}

/// A position in grid cells. `x` is `None` for `{ y: N }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Position {
    pub x: Option<i64>,
    pub y: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    /// The cause.
    pub source: String,
    /// The effect.
    pub target: String,
    pub label: Option<String>,
    pub strength: Strength,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Strength {
    Weak,
    #[default]
    Moderate,
    Strong,
}

/// `index.json` in the bundle folder: every bundled graph, for the landing page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphIndex {
    pub graphs: Vec<GraphIndexEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphIndexEntry {
    pub id: String,
    pub title: String,
    /// True for test graphs (`_`-prefixed), shown only with `?debug`.
    pub hidden: bool,
}
