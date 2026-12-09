//! `cg apply-layout`: write the positions of a layout download's
//! `layout.json` into a graph's node files. Only the `position` lines change.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use cg_content_model::writeback::set_position_in_file;
use cg_content_model::{Position, SAVED_LAYOUT_VERSION, SavedLayout};

use crate::check;
use crate::load::load;

pub fn run(layout: &Path, graph: &Path) -> ExitCode {
    match apply(layout, graph) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("cg apply-layout: {e}");
            ExitCode::FAILURE
        }
    }
}

fn apply(layout_path: &Path, dir: &Path) -> Result<(), String> {
    let json = fs::read_to_string(layout_path).map_err(|e| format!("Can't read {}: {e}", layout_path.display()))?;
    let layout: SavedLayout = serde_json::from_str(&json)
        .map_err(|e| format!("{} isn't a layout from Download layout: {e}", layout_path.display()))?;
    if layout.version != SAVED_LAYOUT_VERSION {
        return Err(format!(
            "{} has layout format {}, but this cg reads {SAVED_LAYOUT_VERSION}.",
            layout_path.display(),
            layout.version
        ));
    }
    let loaded = load(dir).map_err(|e| format!("Can't read {}: {e}", dir.display()))?;
    let Some(graph) = &loaded.graph else {
        print!("{}", check::text(std::slice::from_ref(&loaded)));
        return Err("Nothing was changed. Fix the errors above first.".into());
    };

    // Work out every new file before writing any of them.
    let mut changes: Vec<(PathBuf, String, String)> = Vec::new();
    for (id, &saved) in &layout.anchors {
        let Some(node) = graph.node(id) else {
            eprintln!("Skipping `{id}`: there is no such node in {}.", loaded.dir);
            continue;
        };
        let dated = graph.timeline && node.date.is_some();
        let saved = Position::from(saved);
        let position = Position { x: if dated { None } else { saved.x.or(node.position.and_then(|p| p.x)) }, ..saved };
        if node.position == Some(position) {
            continue;
        }
        let text = set_position_in_file(&node.source_text(), position)
            .ok_or_else(|| format!("{} has no header block.", node.source_path))?;
        changes.push((loaded.path.join(&node.source_path), format!("{}/{}", loaded.dir, node.source_path), text));
    }

    for (path, shown, text) in &changes {
        fs::write(path, text).map_err(|e| format!("Can't write {shown}: {e}"))?;
        println!("Updated {shown}");
    }
    match changes.len() {
        0 => println!("Nothing to change."),
        1 => println!("Changed 1 file."),
        n => println!("Changed {n} files."),
    }
    Ok(())
}
