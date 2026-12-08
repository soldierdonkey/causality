//! Runs `cg check` on fixture folders and compares its output with golden
//! files in `tests/golden/`. Set `UPDATE_GOLDEN=1` to rewrite them.

use std::path::{Path, PathBuf};
use std::process::Command;

fn manifest_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[track_caller]
fn golden(name: &str, actual: &str) {
    let path = manifest_dir().join("tests/golden").join(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(actual, expected, "output differs from {}; rerun with UPDATE_GOLDEN=1 if the change is intended", path.display());
}

fn cg(args: &[&str], summary: Option<&Path>) -> (String, i32) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_cg"));
    cmd.current_dir(manifest_dir()).args(args).env_remove("GITHUB_STEP_SUMMARY");
    if let Some(s) = summary {
        cmd.env("GITHUB_STEP_SUMMARY", s);
    }
    let out = cmd.output().unwrap();
    (String::from_utf8(out.stdout).unwrap(), out.status.code().unwrap())
}

fn temp_file(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("cg-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

#[test]
fn text_format() {
    let (out, code) = cg(&["check", "tests/fixtures/check/broken", "tests/fixtures/check/clean/"], None);
    assert_eq!(code, 1);
    golden("check.txt", &out);
}

#[test]
fn clean_graph_passes() {
    let (out, code) = cg(&["check", "tests/fixtures/check/clean"], None);
    assert_eq!((out.as_str(), code), ("tests/fixtures/check/clean: no problems\n", 0));
}

#[test]
fn github_format_and_step_summary() {
    let summary = temp_file("summary.md");
    std::fs::write(&summary, "Earlier steps' summary.\n\n").unwrap();
    let (out, code) =
        cg(&["check", "--format", "github", "tests/fixtures/check/broken", "tests/fixtures/check/clean"], Some(&summary));
    assert_eq!(code, 1);
    golden("check-github.txt", &out);
    let written = std::fs::read_to_string(&summary).unwrap();
    // Appended, never overwritten.
    let ours = written.strip_prefix("Earlier steps' summary.\n\n").expect("summary was overwritten");
    golden("check-summary.md", ours);
    let _ = std::fs::remove_file(&summary);
}

#[test]
fn files_are_skipped_and_missing_folders_fail() {
    let (out, code) = cg(&["check", "tests/fixtures/check/clean/overview.md", "tests/fixtures/check/clean"], None);
    assert_eq!((out.as_str(), code), ("tests/fixtures/check/clean: no problems\n", 0));
    let (_, code) = cg(&["check", "tests/fixtures/check/nowhere"], None);
    assert_eq!(code, 1);
}
