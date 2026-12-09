# cli

The `cg` binary (`crates/cli/`). It has the commands that authors' CI and developers run: lint a graph, bundle graphs for the app, apply a downloaded layout, and generate the stress graph. It is a thin wrapper over [content-model](content-model.md) and [layout](layout.md).

## Files

- `crates/cli/Cargo.toml`: package `cg`; depends on `cg-content-model` and `cg-layout`.
- `crates/cli/src/main.rs`: argument parsing (clap derive) and dispatch.
- `crates/cli/src/load.rs`: `load()` reads a graph folder from disk (every `.md` as text, other files by name only, hidden files skipped) and calls `parse_graph()`.
- `crates/cli/src/check.rs`: `cg check`: the text and GitHub outputs, and the step summary.
- `crates/cli/tests/check.rs`: runs `cg check` on the fixtures and compares with the golden files.
- `crates/cli/tests/fixtures/check/`: a `broken` graph with one of each common mistake, and a `clean` one.
- `crates/cli/tests/golden/`: expected output (`check.txt`, `check-github.txt`, `check-summary.md`). Regenerate with `UPDATE_GOLDEN=1 cargo test -p cg` and review the diff.
- `crates/cli/src/bundle.rs`: `cg bundle`.
- `crates/cli/tests/bundle.rs`: runs `cg bundle` on `tests/fixtures/bundle/content/` and on the broken check fixtures.
- `crates/cli/tests/fixtures/bundle/content/`: a `history` graph with images (one in a subfolder with a space in its name, one unused, one in inline code) and a hidden `_hidden` graph.
- `crates/cli/src/apply_layout.rs`: `cg apply-layout`.
- `crates/cli/tests/apply_layout.rs`: runs it on a copy of `_feature-test`.
- `crates/cli/src/stress.rs`: `cg stress`: `generate()` (a pure function of the parameters) and its SplitMix64 generator.

## How it works

```
cg check <graph-dir>... [--format text|github]
cg bundle <content-dir> --out <dir> [--include-tests]
cg apply-layout <layout.json> <graph-dir>
cg stress [--nodes 200] [--minor-ratio 0.8] [--seed 1] --out content/_stress
```

- **`check`:** parses each graph, adds a warning for each pair of authored positions that overlap (`add_overlap_warnings`, which runs [layout](layout.md)'s placement; only for graphs without errors), and prints its diagnostics, then one line per graph: `content/assignment: 2 errors, 1 warning` (or `no problems`). It exits with 1 if there are any errors, or if a folder can't be read. Arguments that are files, such as `content/README.md` from `content/*`, are skipped with a note on stderr.
  - File paths in the output are the graph folder as given, joined with the graph-relative path: `content/assignment/nodes/a.md`. Run it from the repo root so GitHub can match them to files.
  - `--format text` (the default) prints `file:line: level: message suggestion`.
  - `--format github` is for GitHub Actions. It writes one `::error file=…,line=…::message` (or `::warning`) workflow command per diagnostic, so the problem shows on the file in GitHub's web UI. Values are escaped as GitHub requires (`%`, line breaks, and `:` `,` in properties). It also **appends** a Markdown report to `$GITHUB_STEP_SUMMARY` if that variable is set: the totals, what errors and warnings mean, and a table per graph with the file, line and problem. A non-programmer sees it on the run page.
- **`bundle`:** checks each graph folder directly under `<content-dir>` (in name order; files and hidden folders are skipped) and prints the diagnostics like `check`. If any graph has an error, it writes nothing and exits with 1. Otherwise it:
  - writes `<out>/<graph-id>.json` (compact JSON of the `Graph`);
  - copies the images the bodies refer to (only those) into `<out>/<graph-id>/`, keeping their path inside the graph folder (`images/a.jpg` → `<out>/<graph-id>/images/a.jpg`). An earlier `<out>/<graph-id>/` is deleted first, so removed images don't linger;
  - rewrites each image path in `body_md` to `graphs/<graph-id>/<path>`, URL-encoded. The `graphs/` prefix is fixed (`SERVED_AT`), because the app serves the bundle from there, whatever `--out` is;
  - writes `<out>/index.json` (`GraphIndex`), and prints one line naming the bundled graphs.

  `_`-prefixed graphs are included only with `--include-tests`, and are marked `hidden`. The formats are in [data-map](../data-map.md#graph-bundle).
- **`apply-layout`:** reads `layout.json` from a [layout download](../data-map.md#layout-download) and applies [content-model write-back](content-model.md#how-it-works) to each listed node's file. It prints each file it changed, then the count (or `Nothing to change.`).
  - A dated node in a timeline graph gets only `y`. Another node keeps its written `x` if the layout gives none.
  - A node already at its position isn't rewritten. An id that isn't in the graph is skipped with a note on stderr.
  - It changes nothing, and exits with 1, if the file isn't a layout of a version it reads, or if the graph has errors (which it prints). Every new file is worked out before any is written.
- **`stress`:** generates a deterministic (seeded) dated graph with the given node count and minor ratio, and writes it to `--out` (`overview.md` and `nodes/node-001.md`…). It is used by [testing](testing.md). The graph has:
  - dates from 1800 to 2000, sorted so that node numbers run forward in time: half at year precision, the rest month or day; 15% ranges (mostly 1–2 years, some 5–30); 10% approximate;
  - exactly `round(nodes × minor-ratio)` minor nodes; half of the minor nodes have no body;
  - five categories, with 5% raw colors and 10% neither;
  - `{ y }` positions on 24 rows for 75% of nodes, none for the rest;
  - 0–3 forward edges per node, to one of the next 30 nodes, with random labels and strengths; one in ten is written as `caused_by` in the effect's file, to exercise merging;
  - sources and wiki links on major nodes, and some very long titles.

  The same seed always gives the same files: the generator is a local SplitMix64, not a crate whose output could change. `cg stress` replaces `<out>/nodes/` only if `<out>` is empty or its `overview.md` says it was generated (`MARKER`), so it can't overwrite a real graph.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `--format` | command line | `text` | Output style of `check` |
| `--include-tests` | command line | off | Also bundle `_`-prefixed graphs |
| `--nodes`, `--minor-ratio`, `--seed` | command line | 200, 0.8, 1 | Shape of the stress graph |

## Tests

- `main.rs`: `Cli::command().debug_assert()` checks that the arguments are well formed.
- `check.rs`: escaping and count phrases.
- `stress.rs`: the default graph (200 nodes, 0.8) parses with no errors and has the promised shape; the same seed gives the same files and another seed doesn't; 1 and 1000 nodes parse.
- `tests/bundle.rs`: JSON and `index.json` contents, image copying (only referenced images, stale ones removed, names with spaces), path rewriting (code left alone), `--include-tests`, and that an error writes nothing.
- `tests/check.rs`: `cg check` in both formats on the fixtures, compared with golden files, including the step summary (appended, never overwritten); files skipped; a missing folder fails.
- `tests/apply_layout.rs`: on a copy of `_feature-test`, only the position lines of the files that need it change; running twice changes nothing; bad input and a broken graph change nothing.

## Changes

- 2026-12-08: `cg apply-layout` writes a downloaded layout into the node files ([M3](../todo/layout-m3-timeline-and-drag.md)).
- 2026-12-08: `cg check` warns about authored positions that overlap ([M3](../todo/layout-m3-timeline-and-drag.md)).
- 2026-12-08: `cg stress`: seeded dated graph with ranges, approximate dates, categories, missing positions and both edge directions ([M1](../roadmap.md)).
- 2026-12-08: `cg bundle`: graph JSON, referenced images copied and rewritten, `index.json`, `--include-tests` ([M1](../roadmap.md)).
- 2026-12-08: `cg check` with text and GitHub output, and a step summary written for authors ([M1](../roadmap.md)).
- 2026-12-08: `cg --help` lists `check`, `bundle`, `apply-layout` and `stress` with their arguments; each is a stub ([M0](../roadmap.md)).
- 2026-12-08: Planned. Not yet built ([M1](../roadmap.md); `apply-layout` in [M3](../todo/layout-m3-timeline-and-drag.md)).

## Gotchas

- The `--format github` output is the main error interface for non-programmers. Phrase messages for them, not for developers.
