//! `cg bundle`: check every graph under a content folder, then write the JSON
//! bundle, the images, and `index.json` for the app.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;
use std::process::ExitCode;

use cg_content_model::images::{self, Target};
use cg_content_model::{Graph, GraphIndex, GraphIndexEntry, is_test_graph};

use crate::check;
use crate::load::{Loaded, load};

/// The folder the app serves bundles from, relative to its page. Image paths
/// in bodies are rewritten to start with it.
const SERVED_AT: &str = "graphs";

pub fn run(content: &Path, out: &Path, include_tests: bool) -> ExitCode {
    match bundle(content, out, include_tests) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("cg bundle: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Returns `Ok(false)` if a graph has errors; nothing is written then.
fn bundle(content: &Path, out: &Path, include_tests: bool) -> io::Result<bool> {
    let mut loaded = Vec::new();
    for dir in graph_dirs(content)? {
        let id = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if is_test_graph(&id) && !include_tests {
            continue;
        }
        loaded.push(load(&dir)?);
    }
    print!("{}", check::text(&loaded));
    if loaded.iter().any(|l| l.errors() > 0) {
        eprintln!("Nothing was bundled, because of the errors above.");
        return Ok(false);
    }
    fs::create_dir_all(out)?;
    let mut index = GraphIndex::default();
    for l in &loaded {
        let graph = write_graph(l, out)?;
        index.graphs.push(GraphIndexEntry {
            id: graph.id.clone(),
            title: graph.overview.title.clone(),
            hidden: is_test_graph(&graph.id),
        });
    }
    fs::write(out.join("index.json"), serde_json::to_string(&index)?)?;
    let names: Vec<String> =
        index.graphs.iter().map(|g| if g.hidden { format!("{} (hidden)", g.id) } else { g.id.clone() }).collect();
    println!("Bundled {} graph{} into {}: {}", names.len(), if names.len() == 1 { "" } else { "s" }, out.display(), names.join(", "));
    Ok(true)
}

/// Every non-hidden folder directly inside `content`, sorted by name.
fn graph_dirs(content: &Path) -> io::Result<Vec<std::path::PathBuf>> {
    let mut dirs = Vec::new();
    for entry in fs::read_dir(content)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() && !entry.file_name().to_string_lossy().starts_with('.') {
            dirs.push(entry.path());
        }
    }
    dirs.sort();
    Ok(dirs)
}

/// Writes `<out>/<id>.json` and copies the graph's images into `<out>/<id>/`,
/// replacing any earlier copy. Returns the graph as written.
fn write_graph(l: &Loaded, out: &Path) -> io::Result<Graph> {
    let mut graph = l.graph.clone().expect("checked for errors");
    let prefix = format!("{SERVED_AT}/{}", images::percent_encode(&graph.id));
    let mut used = BTreeSet::new();
    let mut rewrite = |body: &mut String, md_path: &str| {
        for r in images::extract(body) {
            if let Target::Local(p) = images::resolve(md_path, &r.url) {
                used.insert(p);
            }
        }
        *body = images::rewrite(body, md_path, |p| format!("{prefix}/{}", images::percent_encode(p)));
    };
    rewrite(&mut graph.overview.body_md, "overview.md");
    for n in &mut graph.nodes {
        rewrite(&mut n.body_md, &n.source_path);
    }

    let image_dir = out.join(&graph.id);
    if image_dir.exists() {
        fs::remove_dir_all(&image_dir)?;
    }
    for rel in &used {
        let dest = image_dir.join(rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(l.path.join(rel), dest)?;
    }
    fs::write(out.join(format!("{}.json", graph.id)), serde_json::to_string(&graph)?)?;
    Ok(graph)
}
