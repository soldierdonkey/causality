# content-model

The `cg-content-model` crate. It reads a graph's Markdown files into a validated `Graph`: front matter, `HistDate`, merged edges, positions, and diagnostics in plain English. It also does layout write-back, rewriting the `position:` line of a file without touching anything else. Both [cli](cli.md) and the app use it. The format itself is specified in [data-map.md](../data-map.md).

## Files

- `crates/content-model/Cargo.toml`: no web dependencies ([AGENTS.md](../../AGENTS.md#conventions)). Depends on `saphyr` (YAML), `serde`, and `indexmap` (category order).
- `crates/content-model/src/lib.rs`: `parse_graph()`, `is_test_graph()`, and the public re-exports.
- `crates/content-model/src/graph.rs`: `Graph`, `Overview`, `Relation`, `Node`, `Kind`, `Position`, `Edge`, `Strength`; `BUNDLE_VERSION`, `NEUTRAL_GREY`. These serialize to the bundle as is. Also `GraphIndex` and `GraphIndexEntry`, the shape of the bundle's `index.json`.
- `crates/content-model/src/contrast.rs`: `ratio()` (WCAG contrast of two `#rrggbb` colors), `low_contrast()` (the warning's message and suggestion), `darkened_to_pass()`, `PAGE_BACKGROUND`, `MIN_UI_CONTRAST`.
- `crates/content-model/src/diagnostic.rs`: `Diagnostic` and `Level`.
- `crates/content-model/src/frontmatter.rs`: splits the `---` block from the body, and parses the YAML into a small `Value` tree with file lines. This is the **only** module that uses the YAML crate. It also rephrases the YAML parser's messages in plain English.
- `crates/content-model/src/read.rs`: reads one file's `Value` tree into a raw node or overview, with field-level diagnostics (types, allowed values, unknown fields).
- `crates/content-model/src/date.rs`: `HistDate`, `Precision`, `DateError`; parsing, `display()`, `midpoint()`, `is_range()`, the day-number conversions `days_from_civil()` / `civil_from_days()`, and `format_year()` / `MONTHS` (also used by the app's time ruler).
- `crates/content-model/src/edges.rs`: `merge()` turns every node's `leads_to` and `caused_by` into one list of `Edge`s.
- `crates/content-model/src/validate.rs`: checks that need the whole graph (duplicate ids, categories, `root`, timeline warnings), then builds the `Graph`.
- `crates/content-model/src/suggest.rs`: did-you-mean (`closest()`, `did_you_mean()`), `is_kebab()`, `kebab()`.
- `crates/content-model/src/tests.rs`: `parse_graph` tests, one or more per diagnostic.
- `crates/content-model/src/scan.rs`: finds the parts of a body outside code (fenced blocks and inline code spans), where links and images count.
- `crates/content-model/src/wikilink.rs`: `extract()` finds `[[id]]` and `[[id|text]]`, as `WikiLink { id, text, range, line }`. Public, so the app's Markdown pass can reuse it.
- `crates/content-model/src/images.rs`: `extract()` finds `![alt](path)`; `resolve()` turns a path into a graph-relative `Target`; `rewrite()` and `percent_encode()` are for `cg bundle`; `relative()` writes suggestions.
- `crates/content-model/src/saved.rs`: `SavedLayout`, the saved-layout JSON ([data-map](../data-map.md#saved-layout-localstorage)), used by the app and `cg`.
- `crates/content-model/src/writeback.rs`: `set_position()` and `set_position_in_file()`, targeted edits of `position:`.
- `crates/content-model/tests/writeback.rs`: round trips on every node of the two feature-test graphs.

## How it works

`parse_graph(graph_id: &str, files: &[(&str, &str)], assets: &[&str]) -> (Option<Graph>, Vec<Diagnostic>)` works on in-memory files: `(path, text)` pairs with paths relative to the graph folder (`overview.md`, `nodes/sub/a.md`). `assets` lists every other file in the folder, graph-relative, so that image paths can be checked without reading the images. The CLI reads them from disk, and tests pass them in directly. The app never parses Markdown files; it deserializes the bundle ([data-map](../data-map.md#graph-bundle)).

1. Sort the files by path. Read `overview.md` and every `.md` under `nodes/`. Any other `.md` (except `README.md`) gets a warning, since it is probably a node uploaded to the wrong folder.
2. Split each file into front matter and body. Keep the file byte for byte in three parts, which write-back needs: `source_head`, `front_matter_raw` and `source_tail` (`Node::source_text()` joins them).
3. Parse the front matter into a `Value` tree with lines, then into a raw record (`read.rs`). The `id` defaults to the file name without `.md`; subfolders don't count. A file whose header can't be read still becomes a node with that id, so one broken file doesn't also break every edge that points to it.
4. Drop nodes whose id an earlier file already used (an error).
5. Resolve each node's color: `color` if given, else its `category`'s color from `overview.md`, else `NEUTRAL_GREY`. Warn about each category color, and each node `color`, with under 3:1 contrast against `PAGE_BACKGROUND` (`contrast.rs`). `NEUTRAL_GREY` (`#868c95`) passes.
6. Set `timeline = true` if any node has a date. In timeline mode a dated node's `x` is dropped (with a warning).
7. Merge edges ([data-map rules](../data-map.md#edges)). Every mention of the edge source→target is grouped, whichever file and list it is in. The first `leads_to` mention wins over the first `caused_by` one for `label` and `strength`; a value given on only one side is used. Later mentions in the same list are ignored with a warning. Edges are ordered by their first mention (files in path order). An edge to an unknown node is reported and dropped; an edge from a node to itself is ignored with a warning.
8. Check the wiki links and images in each body, the overview's included. Code blocks and inline code are skipped. A link must open and close on one line.
9. Return the `Graph` if there are no errors, and the diagnostics sorted by file and line.

**Images.** A path is relative to the file it is written in (`../images/a.jpg` in `nodes/a.md`, `images/a.jpg` in `overview.md`), and resolves to a graph-relative path (`images/a.jpg`). `%20`-style escapes are decoded, and `<…>` allows spaces. Web addresses (`https://…`, `data:…`) are left alone. The resolved path must be one of `assets`, matched exactly, so a wrong upper or lower case is caught even on case-insensitive disks.

Text fields are trimmed, and an empty value counts as absent. Words with a fixed set of values (`kind`, `strength`) are matched ignoring case. Colors are stored lowercase.

**`HistDate`:** `{ start: i64, end: i64, precision: Day | Month | Year, approximate: bool }`.
- `start` and `end` are day numbers since 1970-01-01 on the proleptic Gregorian calendar.
- A year-precision date covers the whole year (`1933` covers 1933-01-01 to 1933-12-31). Month precision covers the whole month.
- **BCE:** authors write `-44` or `44 BCE` for 44 BCE. Internally this becomes astronomical year −43, because historians have no year 0 ([decisions](../decisions.md)).
- A range's `precision` is the coarser of its two ends. `display()` shows both ends at that precision: "28 Jun 1919", "c. 1890", "Aug 1942 – Feb 1943", "15 Mar 44 BCE".
- `midpoint()` gives the point the [layout](layout.md) centers a node on: the middle of the days the date covers, as a fractional day number (a single day gives `start + 0.5`).
- `is_range()` is true when the two ends differ at the date's precision (`1914..1918`), and false for one year, month or day.
- `text` keeps what the author wrote, for the bundle.
- A date that can't be parsed gives a `DateError` with an optional reason ("There is no year 0…", "Month 13 doesn't exist…") and an optional suggestion. Suggestions cover month names (`June 1919` → `1919-06`), slashes (`28/06/1919`), decades (`1920s` → `1920..1929`), `~1890`, and ranges written with a dash or "to" (`1914-1918` → `1914..1918`).

**Diagnostics.** Each one has a file, a line, a plain-English message, and an optional suggestion. Errors fail `cg check` and `cg bundle`. Warnings do not.

| Level | Condition | Example message |
| --- | --- | --- |
| error | YAML syntax error | "The header block (between the `---` lines) has a formatting problem on line 6: …" |
| error | missing `title` | "This node has no `title:`." |
| error | duplicate id | "Two nodes are both called `treaty-of-versailles`: nodes/a.md and nodes/b.md." |
| error | edge target doesn't exist | "`leads_to` points to `weimar-hyperinflaton`, which doesn't exist. Did you mean `weimar-hyperinflation`?" |
| error | date can't be parsed | "`date: June 1919` isn't a date this app understands. Try `1919-06`." |
| error | invalid `color`, `kind`, or `strength` | Lists the allowed values |
| error | `category` not defined in `overview.md` | Lists the defined categories |
| error | `root` doesn't exist; `overview.md` missing | — |
| error | `watermark` isn't `true` or `false` | "`watermark: maybe` isn't `true` or `false`." Suggests `watermark: false`, or leaving the line out. |
| warning | merged edge has conflicting labels or strengths | Names both files; says the `leads_to` label wins |
| warning | `x` given for a dated node in timeline mode | "x is ignored because the date decides where this node sits." |
| warning | node has no date in a timeline graph (not given when a `date:` was written but couldn't be read) | "It will be placed between its causes and effects." |
| warning | wiki link to an unknown node | Did-you-mean suggestion |
| error | no header block, or one that never ends | "This file has no header block. It must start with a line of three dashes (`---`)." |
| error | header isn't `field: value` lines; a field has the wrong shape (text vs. list, `position` without `y`, a non-whole cell, `sources` not a list, an edge item without `target:`) | "`position:` needs a `y:`, the row." |
| error | unquoted `#` color, read by YAML as a comment | "`color: #b03a2e` is read as a comment, because it starts with `#`. Put the color in double quotes: …" |
| error | `category` used but `overview.md` defines none | Suggests adding `categories:` or using `color:` |
| warning | unknown field | "`catgory` isn't a field this app knows, so it is ignored. Did you mean `category`?" |
| warning | id isn't kebab-case | Suggests the kebab-case file name or `id:` |
| warning | node has both `category` and `color` | "It is drawn in `color`, but still counts as its category in filters." |
| warning | a category's `color`, or a node's own `color`, has less than 3:1 contrast against the page background | "The color of the `pale` category, `#efe027`, is hard to see against the page background (contrast 1.2:1; at least 3:1 is needed). It is still drawn as written." Suggests a darker color of the same hue. |
| warning | graph has no nodes | "This graph has no nodes yet." |
| warning | `.md` file outside `nodes/` | "This file isn't in the `nodes` folder, so it isn't part of the graph." |
| warning | the same list names one target twice | "`leads_to` lists `b` more than once. Only the first one is used." |
| warning | edge from a node to itself | "`leads_to` points to this node itself, so it is ignored." |
| error | image file doesn't exist | "The image `../images/b.jpeg` doesn't exist. Did you mean `../images/b.jpg`?" |
| error | image path leaves the graph folder, or starts with `/` | "The image `../../x.png` is outside this graph's folder. Each graph is self-contained." |

A YAML syntax error is reported on the line the parser stopped at. Common parser messages are rephrased (`plain_yaml_error()` in `frontmatter.rs`): a colon in an unquoted value, a field written twice, tabs, and uneven indentation. Missing-field errors (`title`, `overview.md`) point at line 1.

**Write-back.** `writeback::set_position(header, Position) -> String` edits a header block; `set_position_in_file(text, Position)` edits a whole file. It is a line scanner, so the YAML crate stays out of this path and nothing is reserialized.
- It finds the top-level `position` key: at column 0 (or wherever the header's first field starts), plain or quoted.
- The entry is that line plus the lines that continue it: indented lines, a list written under the key in the same column, and the rest of an unclosed `[` or `{`. It is replaced by one line.
- A comment at the end of the `position:` line is kept, as are comment and blank lines inside a multi-line entry.
- Without a `position`, the line is inserted after the `date` entry, or else after `title`, or else at the end.
- Every other byte stays the same, including comments, quoting, line endings and a byte-order mark. A new line uses the neighbouring line's ending.
- It writes `{ y: N }` for a `Position` with no `x` (dated nodes in timeline mode), and `{ x: N, y: N }` otherwise.

## Config / tunables

None.

## Tests

- Every date form in [data-map](../data-map.md#dates), including BCE, mixed-precision ranges, approximate dates, and invalid input.
- Front matter edge cases: missing block, empty block, Windows line endings, Unicode titles.
- Edge merging: duplicates, conflicting labels and strengths, cycles, A↔B.
- One test per diagnostic row above, which checks both the line number and the message.
- Write-back (unit): every inline and multi-line form, comments kept, insertion after `date` or `title` (including a block-scalar title), only the top-level key touched, CRLF and byte-order mark, writing twice.
- Write-back round trip (`tests/writeback.rs`): every node of `_feature-test` and `_feature-test-undated` is rewritten; all other lines are byte for byte the same, and the files parse back to the same graph with the new positions.

## Changes

- 2026-12-11: `overview.md` takes an optional `watermark: true | false` (default `true`); `Overview::watermark` is `#[serde(default)]` to true, so `BUNDLE_VERSION` stays 2 and older bundles still load. Checked: unit (`watermark_can_be_turned_off`, `watermark_must_be_true_or_false`); `_feature-test-undated` sets `watermark: false`.
- 2026-12-11: `cg check` warns when a category color or a node `color` is hard to see against the page (under 3:1, WCAG 2.2 AA), and suggests a darker color. `NEUTRAL_GREY` moved from `#8a9099` (2.95:1) to `#868c95` (3.1:1). Checked: unit (`contrast.rs`, `low_contrast_colors_warn`); `_feature-test`'s `raw-color` is pale on purpose; the other graphs check clean ([M7](../roadmap.md)).
- 2026-12-08: Layout write-back (`writeback.rs`). The bundle keeps each node file byte for byte (`source_head`, `source_tail`); `BUNDLE_VERSION` is 2 ([M3](../roadmap.md)).
- 2026-12-08: `SavedLayout`, the shape of a saved layout ([M3](../roadmap.md)).
- 2026-12-08: `date::format_year` and `date::MONTHS` are public, for the app's time ruler ([M2](../roadmap.md)).
- 2026-12-08: Warn about `.md` files outside `nodes/`; an unreadable `date:` no longer also counts as a missing one ([M1](../roadmap.md)).
- 2026-12-08: Wiki links and images: `wikilink::extract()`, `images::extract()`/`resolve()`/`rewrite()`; unknown links warn and missing or misplaced images are errors, both with did-you-mean. `parse_graph()` takes `assets` ([M1](../roadmap.md)).
- 2026-12-08: Edge merging: `leads_to` and `caused_by` become one edge, with conflict warnings on the `caused_by` side; unknown targets get a did-you-mean ([M1](../roadmap.md)).
- 2026-12-08: `parse_graph()`: front matter with saphyr, the `Graph` types, ids from file names, category colors, the `timeline` flag, and every field and graph diagnostic except edges and links, with did-you-mean suggestions ([M1](../roadmap.md)).
- 2026-12-08: `HistDate`: every date form in data-map, BCE without a year 0, mixed-precision ranges, approximate dates, `display()`, `midpoint()`, and suggestions for unreadable dates ([M1](../roadmap.md)).
- 2026-12-08: Empty crate with `is_test_graph()` and one test ([M0](../roadmap.md)).
- 2026-12-08: Planned. Not yet built ([M1](../roadmap.md); write-back in [M3](../roadmap.md)).

## Gotchas

- The Rust YAML crate ecosystem changes often. Keep the YAML crate inside `frontmatter.rs` so it is easy to replace. **Chosen in M1: `saphyr` 0.4** (YAML 1.2, default features off). `serde_yaml` is archived and `serde_yml` deprecated; saphyr's `MarkedYaml` gives a line for every value, which every diagnostic needs, and no serde layer is needed because `read.rs` converts the tree by hand into plain-English errors.
- YAML 1.2 reads `#` after a space as the start of a comment, so an unquoted `color: #b03a2e` arrives as an empty value. `read.rs` looks at the source line to explain this.
- YAML 1.2 has no date type: `1919-06-28` is a string and `1933` an integer. Both reach `HistDate::parse` as text.
- Renaming a node file changes its id and breaks links to it. The linter's did-you-mean suggestion is the safety net.
- Wiki links and images inside indented (four-space) code blocks are still counted, because `scan.rs` only recognizes fenced code.
- Write-back must never reserialize YAML, because that would drop authors' comments and formatting.
- Write-back doesn't parse YAML, so a line starting `position:` inside a quoted string that runs over several lines at column 0 would fool it. Block scalars are safe, as their lines are indented.
