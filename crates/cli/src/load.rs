//! Reads a graph folder from disk and parses it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use cg_content_model::{Diagnostic, Graph, parse_graph};

/// A graph folder after parsing.
pub struct Loaded {
    /// The folder as the user wrote it, with `/` separators and no trailing
    /// slash, for messages: `content/assignment`.
    pub dir: String,
    /// The graph folder on disk.
    pub path: PathBuf,
    /// `None` if there are errors.
    pub graph: Option<Graph>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Loaded {
    pub fn errors(&self) -> usize {
        self.diagnostics.iter().filter(|d| d.is_error()).count()
    }

    pub fn warnings(&self) -> usize {
        self.diagnostics.len() - self.errors()
    }

    /// A diagnostic's file as a path from where `cg` was run.
    pub fn file_path(&self, d: &Diagnostic) -> String {
        format!("{}/{}", self.dir, d.file)
    }
}

/// Reads every file in `dir`: `.md` files as text, others only by name.
/// Hidden files (starting with `.`) are skipped.
pub fn load(dir: &Path) -> io::Result<Loaded> {
    let mut md = Vec::new();
    let mut assets = Vec::new();
    let mut unreadable = Vec::new();
    walk(dir, String::new(), &mut |rel, path| {
        if rel.ends_with(".md") {
            match fs::read(path) {
                Ok(bytes) => match String::from_utf8(bytes) {
                    Ok(text) => md.push((rel, text)),
                    Err(_) => unreadable.push(rel),
                },
                Err(e) => return Err(e),
            }
        } else {
            assets.push(rel);
        }
        Ok(())
    })?;
    let id = graph_id(dir)?;
    let files: Vec<(&str, &str)> = md.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    let assets: Vec<&str> = assets.iter().map(String::as_str).collect();
    let (mut graph, mut diagnostics) = parse_graph(&id, &files, &assets);
    for rel in unreadable {
        diagnostics.push(
            Diagnostic::error(&rel, 1, "This file isn't saved as UTF-8 text, so it can't be read.")
                .with_suggestion(Some("Save it again as UTF-8 in your editor.".into())),
        );
        graph = None;
    }
    Ok(Loaded { dir: display_dir(dir), path: dir.to_path_buf(), graph, diagnostics })
}

/// Visits every non-hidden file under `dir`, in sorted order, with its path
/// relative to the graph folder.
fn walk(
    dir: &Path,
    prefix: String,
    visit: &mut dyn FnMut(String, &Path) -> io::Result<()>,
) -> io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let rel = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            walk(&path, rel, visit)?;
        } else {
            visit(rel, &path)?;
        }
    }
    Ok(())
}

/// The graph id: the folder's name.
fn graph_id(dir: &Path) -> io::Result<String> {
    let dir = fs::canonicalize(dir)?;
    Ok(dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

fn display_dir(dir: &Path) -> String {
    let s = dir.to_string_lossy().replace('\\', "/");
    let s = s.trim_end_matches('/');
    let s = s.strip_prefix("./").unwrap_or(s);
    if s.is_empty() { ".".into() } else { s.to_string() }
}
