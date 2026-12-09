//! `cg check`: print each graph's diagnostics, as text or as GitHub Actions
//! annotations plus a step summary.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use cg_content_model::{Diagnostic, Level};

use crate::Format;
use crate::load::{Loaded, load};

pub fn run(graphs: &[PathBuf], format: Format) -> ExitCode {
    let mut loaded = Vec::new();
    let mut failed = false;
    for dir in graphs {
        if dir.is_file() {
            eprintln!("Skipping {}: it is a file, not a graph folder.", dir.display());
            continue;
        }
        match load(dir) {
            Ok(mut l) => {
                add_overlap_warnings(&mut l);
                loaded.push(l);
            }
            Err(e) => {
                eprintln!("Can't read {}: {e}", dir.display());
                failed = true;
            }
        }
    }
    let out = match format {
        Format::Text => text(&loaded),
        Format::Github => github(&loaded),
    };
    print!("{out}");
    if let Format::Github = format
        && let Some(path) = std::env::var_os("GITHUB_STEP_SUMMARY") {
            let written = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .and_then(|mut f| f.write_all(summary(&loaded).as_bytes()));
            if let Err(e) = written {
                eprintln!("Can't write the step summary to {}: {e}", PathBuf::from(path).display());
            }
        }
    if failed || loaded.iter().any(|l| l.errors() > 0) { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

/// Warns about authored positions that overlap, which only the layout can
/// tell: it needs the time scale. Graphs with errors aren't laid out.
fn add_overlap_warnings(l: &mut Loaded) {
    let Some(graph) = &l.graph else { return };
    for o in cg_layout::authored_overlaps(graph) {
        let (kept, moved) = (&graph.nodes[o.kept], &graph.nodes[o.moved]);
        // The header block starts on line 2 of the file.
        let line = moved.front_matter_raw.lines().position(|l| l.starts_with("position")).map_or(1, |i| i + 2);
        l.diagnostics.push(
            Diagnostic::warning(
                &moved.source_path,
                line,
                format!("`{}` and `{}` overlap on row {}; `{}` will be moved.", kept.id, moved.id, o.row, moved.id),
            )
            .with_suggestion(Some("Give one of them a different `y:`.".into())),
        );
    }
    l.diagnostics.sort_by(|a, b| (&a.file, a.line, a.level).cmp(&(&b.file, b.line, b.level)));
}

/// "2 errors, 1 warning" or "no problems".
fn counts(errors: usize, warnings: usize) -> String {
    let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    match (errors, warnings) {
        (0, 0) => "no problems".into(),
        (e, 0) => plural(e, "error"),
        (0, w) => plural(w, "warning"),
        (e, w) => format!("{}, {}", plural(e, "error"), plural(w, "warning")),
    }
}

/// `file:line: level: message`, then one summary line per graph.
pub fn text(graphs: &[Loaded]) -> String {
    let mut out = String::new();
    for g in graphs {
        for d in &g.diagnostics {
            let _ = writeln!(out, "{}:{}: {}: {}", g.file_path(d), d.line, d.level, d.text());
        }
        let _ = writeln!(out, "{}: {}", g.dir, counts(g.errors(), g.warnings()));
    }
    out
}

/// One `::error` or `::warning` workflow command per diagnostic, then the
/// same summary lines as `text`.
pub fn github(graphs: &[Loaded]) -> String {
    let mut out = String::new();
    for g in graphs {
        for d in &g.diagnostics {
            let command = match d.level {
                Level::Error => "error",
                Level::Warning => "warning",
            };
            let _ = writeln!(
                out,
                "::{command} file={},line={}::{}",
                escape_property(&g.file_path(d)),
                d.line,
                escape_data(&d.text())
            );
        }
        let _ = writeln!(out, "{}: {}", g.dir, counts(g.errors(), g.warnings()));
    }
    out
}

fn escape_data(s: &str) -> String {
    s.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A")
}

fn escape_property(s: &str) -> String {
    escape_data(s).replace(':', "%3A").replace(',', "%2C")
}

/// A Markdown report for `$GITHUB_STEP_SUMMARY`, written for authors.
pub fn summary(graphs: &[Loaded]) -> String {
    let errors: usize = graphs.iter().map(Loaded::errors).sum();
    let warnings: usize = graphs.iter().map(Loaded::warnings).sum();
    let mut out = String::from("## Content check\n\n");
    if errors + warnings == 0 {
        let n = graphs.len();
        let _ = writeln!(out, "✅ No problems in {n} graph{}.\n", if n == 1 { "" } else { "s" });
        return out;
    }
    let verdict = if errors > 0 {
        "Errors stop the site from updating until they are fixed. Warnings don't."
    } else {
        "Warnings don't stop the site from updating, but are worth a look."
    };
    let _ = writeln!(out, "**{}.** {verdict}\n", capitalize(&counts(errors, warnings)));
    for g in graphs {
        let _ = writeln!(out, "### `{}`\n", g.dir);
        if g.diagnostics.is_empty() {
            out.push_str("✅ No problems.\n\n");
            continue;
        }
        out.push_str("| | Where | Problem |\n| --- | --- | --- |\n");
        for d in &g.diagnostics {
            let level = match d.level {
                Level::Error => "❌ Error",
                Level::Warning => "⚠️ Warning",
            };
            let _ = writeln!(out, "| {level} | `{}`, line {} | {} |", d.file, d.line, table_cell(&d.text()));
        }
        out.push('\n');
    }
    out
}

fn table_cell(s: &str) -> String {
    s.replace('|', "\\|").replace(['\n', '\r'], " ")
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping() {
        assert_eq!(escape_data("50% done\nnext"), "50%25 done%0Anext");
        assert_eq!(escape_property("a:b,c"), "a%3Ab%2Cc");
        assert_eq!(table_cell("a | b\nc"), "a \\| b c");
    }

    #[test]
    fn count_phrases() {
        assert_eq!(counts(0, 0), "no problems");
        assert_eq!(counts(1, 0), "1 error");
        assert_eq!(counts(2, 1), "2 errors, 1 warning");
        assert_eq!(capitalize("2 errors"), "2 errors");
        assert_eq!(capitalize("no problems"), "No problems");
    }
}
