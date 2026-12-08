# cli

The `cg` binary (`crates/cli/`). It has the commands that authors' CI and developers run: lint a graph, bundle graphs for the app, apply a downloaded layout, and generate the stress graph. It is a thin wrapper over [content-model](content-model.md) and [layout](layout.md).

## Files

- `crates/cli/Cargo.toml`: package `cg`.
- `crates/cli/src/main.rs`: argument parsing (clap derive). In M0 every subcommand prints `cg <command>: not yet implemented` and exits with 1.
- `crates/cli/src/check.rs` (planned): `cg check`, with text and GitHub output.
- `crates/cli/src/bundle.rs` (planned): `cg bundle`.
- `crates/cli/src/apply_layout.rs` (planned): `cg apply-layout`.
- `crates/cli/src/stress.rs` (planned): `cg stress`.

## How it works

```
cg check <graph-dir>... [--format text|github]
cg bundle <content-dir> --out <dir> [--include-tests]
cg apply-layout <layout.json> <graph-dir>
cg stress [--nodes 200] [--minor-ratio 0.8] [--seed 1] --out content/_stress
```

- **`check`:** parses each graph and prints its diagnostics. It exits with 1 if there are any errors.
  - `--format text` (the default) prints `file:line: level: message`.
  - `--format github` is for GitHub Actions. It writes one `::error file=…,line=…::message` annotation per diagnostic, so the problem shows on the file in GitHub's web UI. It also writes a Markdown table to `$GITHUB_STEP_SUMMARY`, so a non-programmer sees a readable list on the run page.
- **`bundle`:** checks each graph folder under `<content-dir>` and fails on any error. It then:
  - writes `<out>/<graph-id>.json`;
  - copies the referenced images into `<out>/<graph-id>/images/` and rewrites their paths;
  - writes `<out>/index.json`.

  `_`-prefixed graphs are included only with `--include-tests`, and are marked `hidden`. The formats are in [data-map](../data-map.md#graph-bundle).
- **`apply-layout`:** reads `layout.json` from a [layout download](../data-map.md#layout-download) and applies [content-model write-back](content-model.md#how-it-works) to each listed node's file. It prints each file it changed.
- **`stress`:** generates a deterministic (seeded) dated graph with the given node count and minor ratio. It includes random edges, ranges, categories, and some missing positions. It is used by [testing](testing.md).

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `--format` | command line | `text` | Output style of `check` |
| `--include-tests` | command line | off | Also bundle `_`-prefixed graphs |
| `--nodes`, `--minor-ratio`, `--seed` | command line | 200, 0.8, 1 | Shape of the stress graph |

## Tests

- `main.rs`: `Cli::command().debug_assert()` checks that the arguments are well formed.
- Integration tests run `cg check` and `cg bundle` on small fixture folders and compare their output with golden files.
- `apply-layout` is tested on a copy of `_feature-test`. Only the position lines may change.

## Changes

- 2026-12-08: `cg --help` lists `check`, `bundle`, `apply-layout` and `stress` with their arguments; each is a stub ([M0](../todo/general-m0-scaffold.md)).
- 2026-12-08: Planned. Not yet built ([M1](../todo/content-model-m1-parse-and-validate.md); `apply-layout` in [M3](../todo/layout-m3-timeline-and-drag.md)).

## Gotchas

- The `--format github` output is the main error interface for non-programmers. Phrase messages for them, not for developers.
