//! Runs `cg bundle` on fixture content folders.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use cg_content_model::{Graph, GraphIndex, GraphIndexEntry};

fn manifest_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn out_dir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("cg-bundle-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

fn bundle(content: &str, out: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cg"))
        .current_dir(manifest_dir())
        .args(["bundle", content, "--out"])
        .arg(out)
        .args(extra)
        .output()
        .unwrap()
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> T {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn writes_graphs_images_and_index() {
    let out = out_dir("full");
    // A stale image from an earlier run must disappear.
    std::fs::create_dir_all(out.join("history/images")).unwrap();
    std::fs::write(out.join("history/images/stale.png"), "old").unwrap();

    let o = bundle("tests/fixtures/bundle/content", &out, &["--include-tests"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).contains("Bundled 2 graphs into"));

    let index: GraphIndex = read_json(&out.join("index.json"));
    assert_eq!(
        index.graphs,
        [
            GraphIndexEntry { id: "_hidden".into(), title: "Hidden test graph".into(), hidden: true },
            GraphIndexEntry { id: "history".into(), title: "A small history".into(), hidden: false },
        ]
    );

    let g: Graph = read_json(&out.join("history.json"));
    assert_eq!((g.id.as_str(), g.nodes.len(), g.edges.len()), ("history", 2, 1));
    assert!(g.timeline);
    assert_eq!(g.overview.body_md, "![Map](graphs/history/images/maps/europe%201914.png) and [[start]].");
    let start = g.node("start").unwrap();
    assert!(start.body_md.starts_with("![Photo](graphs/history/images/photo.png \"A photo\")\n![Web](https://example.org/x.png)\n"));
    assert!(start.body_md.contains("`![in code](../images/unused.png)`"), "code is left alone");
    assert_eq!(g.node("finish").unwrap().body_md, "![Again](graphs/history/images/photo.png)");
    assert!(start.front_matter_raw.starts_with("title: Start\n"));

    // Only referenced images are copied.
    let copied = |p: &str| out.join("history").join(p);
    assert_eq!(std::fs::read_to_string(copied("images/photo.png")).unwrap(), "PNG-photo\n");
    assert_eq!(std::fs::read_to_string(copied("images/maps/europe 1914.png")).unwrap(), "PNG-map\n");
    assert!(!copied("images/unused.png").exists());
    assert!(!copied("images/stale.png").exists());
    assert!(out.join("_hidden.json").exists());
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn test_graphs_need_include_tests() {
    let out = out_dir("no-tests");
    let o = bundle("tests/fixtures/bundle/content", &out, &[]);
    assert!(o.status.success());
    let index: GraphIndex = read_json(&out.join("index.json"));
    assert_eq!(index.graphs.len(), 1);
    assert_eq!(index.graphs[0].id, "history");
    assert!(!out.join("_hidden.json").exists());
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn errors_stop_everything() {
    let out = out_dir("broken");
    // tests/fixtures/check holds the `broken` graph next to the `clean` one.
    let o = bundle("tests/fixtures/check", &out, &[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stdout).contains("tests/fixtures/check/broken: 5 errors, 1 warning"));
    assert!(String::from_utf8_lossy(&o.stderr).contains("Nothing was bundled"));
    assert!(!out.exists());
}
