//! Runs `cg apply-layout` on a copy of `_feature-test`. Only position lines
//! may change.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn temp_dir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("cg-apply-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let dest = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}

/// A copy of `_feature-test` in a fresh folder, and that folder.
fn graph_copy(name: &str) -> (PathBuf, PathBuf) {
    let work = temp_dir(name);
    let graph = work.join("_feature-test");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/_feature-test"), &graph);
    (work, graph)
}

/// Every file under `dir`, by relative path.
fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path.strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/");
                out.insert(rel, fs::read(path).unwrap());
            }
        }
    }
    out
}

fn apply(work: &Path, graph: &Path, json: &str) -> Output {
    let layout = work.join("layout.json");
    fs::write(&layout, json).unwrap();
    Command::new(env!("CARGO_BIN_EXE_cg")).arg("apply-layout").arg(layout).arg(graph).output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn changes_only_the_position_lines() {
    let (work, graph) = graph_copy("ok");
    let before = snapshot(&graph);
    // A dated node with a row, one without, one in a subfolder, the undated
    // node, a node already where the layout puts it, and one that is gone.
    let json = r#"{"version":1,"anchors":{
        "first-event":{"y":12},
        "second-event":{"x":99,"y":-4},
        "caesar-assassinated":{"y":3},
        "undated-node":{"x":5,"y":9},
        "mutual-a":{"y":2},
        "no-such-node":{"y":1}}}"#;
    let o = apply(&work, &graph, json);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(text(&o.stderr).contains("no-such-node"));
    let stdout = text(&o.stdout);
    assert!(stdout.contains("Changed 4 files.") && !stdout.contains("mutual-a"), "{stdout}");

    let after = snapshot(&graph);
    assert_eq!(before.keys().collect::<Vec<_>>(), after.keys().collect::<Vec<_>>());
    let changed: BTreeMap<&str, String> = after
        .iter()
        .filter(|(path, bytes)| before[*path] != **bytes)
        .map(|(path, bytes)| {
            let (old, new) = (text(&before[path]), text(bytes));
            let other = |s: &str| s.lines().filter(|l| !l.starts_with("position:")).map(String::from).collect::<Vec<_>>();
            assert_eq!(other(&old), other(&new), "{path}");
            let line = new.lines().find(|l| l.starts_with("position:")).unwrap().to_string();
            (path.as_str(), line)
        })
        .collect();
    assert_eq!(
        changed.into_iter().collect::<Vec<_>>(),
        [
            ("nodes/bce/caesar-assassinated.md", "position: { y: 3 }".to_string()),
            ("nodes/first-event.md", "position: { y: 12 }".to_string()),
            // A dated node gets no x, whatever the layout says.
            ("nodes/second-event.md", "position: { y: -4 }".to_string()),
            ("nodes/undated-node.md", "position: { x: 5, y: 9 }".to_string()),
        ]
    );

    // Applying it again finds nothing to do.
    let o = apply(&work, &graph, json);
    assert!(o.status.success() && text(&o.stdout).contains("Nothing to change."));
    fs::remove_dir_all(work).unwrap();
}

#[test]
fn refuses_what_it_cannot_apply() {
    let (work, graph) = graph_copy("bad");
    let before = snapshot(&graph);
    for json in ["not json", r#"{"version":9,"anchors":{"first-event":{"y":1}}}"#] {
        assert!(!apply(&work, &graph, json).status.success(), "{json}");
    }
    assert_eq!(snapshot(&graph), before);

    // A graph with errors is left alone.
    fs::write(graph.join("nodes/broken.md"), "---\nkind: minor\n---\n").unwrap();
    let o = apply(&work, &graph, r#"{"version":1,"anchors":{"first-event":{"y":1}}}"#);
    assert!(!o.status.success());
    assert!(text(&o.stdout).contains("no `title:`"), "{}", text(&o.stdout));
    assert_eq!(text(&fs::read(graph.join("nodes/first-event.md")).unwrap()), text(&before["nodes/first-event.md"]));
    fs::remove_dir_all(work).unwrap();
}
