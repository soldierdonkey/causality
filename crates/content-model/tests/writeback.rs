//! Write-back round trips on the real test graphs: rewriting every node's
//! position changes the position line and nothing else.

use std::fs;
use std::path::{Path, PathBuf};

use cg_content_model::writeback::set_position_in_file;
use cg_content_model::{Graph, Position, parse_graph};

/// Every `.md` file under `dir` as (path in the graph folder, text), and the
/// other files' paths.
fn read(dir: &Path, prefix: &str, md: &mut Vec<(String, String)>, assets: &mut Vec<String>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        let rel = format!("{prefix}{}", path.file_name().unwrap().to_str().unwrap());
        if path.is_dir() {
            read(&path, &format!("{rel}/"), md, assets);
        } else if rel.ends_with(".md") {
            md.push((rel, fs::read_to_string(path).unwrap()));
        } else {
            assets.push(rel);
        }
    }
}

fn parse(md: &[(String, String)], assets: &[String]) -> Graph {
    let files: Vec<(&str, &str)> = md.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    let assets: Vec<&str> = assets.iter().map(String::as_str).collect();
    let (graph, diags) = parse_graph("g", &files, &assets);
    graph.unwrap_or_else(|| panic!("{diags:?}"))
}

/// The file's lines without its `position` line.
fn other_lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').filter(|l| !l.starts_with("position:")).collect()
}

#[test]
fn only_the_position_line_changes() {
    for graph in ["_feature-test", "_feature-test-undated"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content").join(graph);
        let (mut md, mut assets) = (Vec::new(), Vec::new());
        read(&dir, "", &mut md, &mut assets);
        let before = parse(&md, &assets);

        // The bundle holds each file byte for byte.
        for node in &before.nodes {
            let (_, text) = md.iter().find(|(p, _)| *p == node.source_path).unwrap();
            assert_eq!(&node.source_text(), text, "{graph}/{}", node.source_path);
        }

        let mut expected = Vec::new();
        for (k, node) in before.nodes.iter().enumerate() {
            let dated = before.timeline && node.date.is_some();
            let position = Position { x: (!dated).then_some(3 * k as i64), y: 40 + k as i64 };
            expected.push((node.id.clone(), position));
            let (_, text) = md.iter_mut().find(|(p, _)| *p == node.source_path).unwrap();
            let new = set_position_in_file(&node.source_text(), position).unwrap();
            assert_eq!(other_lines(&new), other_lines(text), "{graph}/{}", node.source_path);
            assert_eq!(new.lines().filter(|l| l.starts_with("position:")).count(), 1);
            *text = new;
        }

        // The rewritten files read back with the new positions and are
        // otherwise the same graph.
        let after = parse(&md, &assets);
        for ((id, position), (old, new)) in expected.iter().zip(before.nodes.iter().zip(&after.nodes)) {
            assert_eq!(new.position, Some(*position), "{graph}/{id}");
            let mut old = old.clone();
            old.position = new.position;
            old.front_matter_raw.clone_from(&new.front_matter_raw);
            assert_eq!(&old, new);
        }
        assert_eq!(after.edges, before.edges);
    }
}
