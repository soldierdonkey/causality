# content-model-m1-parse-and-validate

Parse and validate the whole content format. Ship `cg check`, `cg bundle` and `cg stress`, and write the test graphs. Every later milestone depends on this data.

- **Feature:** `content-model` ([doc](../features/content-model.md)); also [cli](../features/cli.md), [testing](../features/testing.md)
- **Added:** 2026-12-08
- **Progress:** 10/12 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** the unit tests pass; `_feature-test` and `_feature-test-undated` bundle; every diagnostic gives a plain-English message with file and line.

## Steps

- [x] Choose and pin the YAML crate (record it in the content-model doc); `frontmatter.rs` splits and parses
- [x] Node and overview types for every field in [data-map](../data-map.md); `id` defaults to the file name
- [x] `HistDate`: every form, including BCE (no year 0), ranges, approximate dates; `display()` and `midpoint()`
- [x] Merge `leads_to` and `caused_by`, with conflict warnings
- [x] Category → color resolution; `timeline` flag
- [x] Every diagnostic in the [content-model table](../features/content-model.md#how-it-works), with did-you-mean suggestions
- [x] Wiki-link extraction and validation
- [x] `cg check` (text and `--format github`, including `$GITHUB_STEP_SUMMARY`)
- [x] `cg bundle` (JSON with `front_matter_raw`, images copied and rewritten, `index.json`, `--include-tests`)
- [x] `cg stress`
- [ ] Write the full `_feature-test` (the checklist in [testing](../features/testing.md#how-it-works)) and `_feature-test-undated`
- [ ] Turn on the `check` and `bundle` steps in `pages.yml`; update docs and the feature map

## Files

- `crates/content-model/src/*.rs`
- `crates/cli/src/*.rs`
- `content/_feature-test/`, `content/_feature-test-undated/`
- `.github/workflows/pages.yml`

## Notes
