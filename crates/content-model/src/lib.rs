//! Reads a graph's Markdown files into a validated `Graph`.
//!
//! See `docs/features/content-model.md`.

pub mod contrast;
pub mod date;
mod diagnostic;
mod edges;
mod frontmatter;
mod graph;
pub mod images;
mod read;
mod saved;
mod scan;
pub mod suggest;
mod validate;
pub mod wikilink;
pub mod writeback;

pub use date::{HistDate, Precision};
pub use diagnostic::{Diagnostic, Level};
pub use saved::{SAVED_LAYOUT_VERSION, SavedLayout, SavedPosition};
pub use graph::{
    BUNDLE_VERSION, Edge, Graph, GraphIndex, GraphIndexEntry, Kind, NEUTRAL_GREY, Node, Overview, Position, Relation, Strength,
};

/// Whether a graph id names a test graph: folders whose names start with `_`
/// are hidden from the landing page unless `?debug` is set (docs/data-map.md).
pub fn is_test_graph(graph_id: &str) -> bool {
    graph_id.starts_with('_')
}

/// Parses and validates one graph folder held in memory.
///
/// `files` are `(path, text)` pairs, with paths relative to the graph folder
/// and `/` separators. `overview.md` and every `.md` under `nodes/` are read.
/// Any other `.md` file gets a warning, since it is probably a node in the
/// wrong folder; `README.md` files are ignored. `assets` lists every other file in the folder
/// (graph-relative), so image paths can be checked. Returns the graph if there
/// are no errors, and every diagnostic, sorted by file and line.
pub fn parse_graph(graph_id: &str, files: &[(&str, &str)], assets: &[&str]) -> (Option<Graph>, Vec<Diagnostic>) {
    let mut files: Vec<(&str, &str)> = files.to_vec();
    files.sort_by(|a, b| a.0.cmp(b.0));
    let mut diags = Vec::new();
    let mut overview = None;
    let mut nodes = Vec::new();
    for (path, text) in files {
        if path == validate::OVERVIEW_PATH {
            overview = Some(read::read_overview(path, text, &mut diags));
        } else if path.starts_with("nodes/") && path.ends_with(".md") {
            nodes.push(read::read_node(path, text, &mut diags));
        } else if path.ends_with(".md") && !path.rsplit('/').next().unwrap_or(path).eq_ignore_ascii_case("readme.md") {
            diags.push(
                Diagnostic::warning(path, 1, "This file isn't in the `nodes` folder, so it isn't part of the graph.")
                    .with_suggestion(Some("Move it into `nodes/` if it is meant to be a node.".into())),
            );
        }
    }
    let graph = validate::build(graph_id, overview, nodes, assets, &mut diags);
    sort_diagnostics(&mut diags);
    (graph, diags)
}

/// Orders diagnostics by file, then line, then errors before warnings.
fn sort_diagnostics(diags: &mut [Diagnostic]) {
    diags.sort_by(|a, b| (&a.file, a.line, a.level).cmp(&(&b.file, b.line, b.level)));
}

#[cfg(test)]
mod tests;
