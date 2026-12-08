# content-model

The `cg-content-model` crate. It reads a graph's Markdown files into a validated `Graph`: front matter, `HistDate`, merged edges, positions, and diagnostics in plain English. It also does layout write-back, rewriting the `position:` line of a file without touching anything else. Both [cli](cli.md) and the app use it. The format itself is specified in [data-map.md](../data-map.md).

## Files

- `crates/content-model/Cargo.toml`: no web dependencies ([AGENTS.md](../../AGENTS.md#conventions)).
- `crates/content-model/src/lib.rs`: `is_test_graph()` (M0). Planned for M1: the `Graph`, `Node`, `Edge`, `Overview`, and `Diagnostic` types; `parse_graph()`.
- `crates/content-model/src/frontmatter.rs` (planned): splits the `---` block and parses YAML into structs. This is the **only** module that uses the YAML crate.
- `crates/content-model/src/date.rs`: `HistDate`, `Precision`, `DateError`; parsing, `display()`, `midpoint()`, `is_range()`, and the day-number conversions `days_from_civil()` / `civil_from_days()`.
- `crates/content-model/src/edges.rs` (planned): merges `leads_to` and `caused_by`.
- `crates/content-model/src/validate.rs` (planned): errors and warnings.
- `crates/content-model/src/wikilink.rs` (planned): extracts `[[id]]` and `[[id|text]]`.
- `crates/content-model/src/writeback.rs` (planned): targeted edits of `position:`.

## How it works

`parse_graph(files: &[(path, text)]) -> (Option<Graph>, Vec<Diagnostic>)` works on in-memory files. The CLI reads them from disk, and tests pass them in directly. The app never parses Markdown files; it deserializes the bundle ([data-map](../data-map.md#graph-bundle)).

1. Split each file into front matter and body. Keep the raw front matter text, which write-back needs.
2. Parse the front matter. The `id` defaults to the file name.
3. Resolve each node's `category` to a color through `overview.md`.
4. Merge edges ([data-map rules](../data-map.md#edges)).
5. Set `timeline = true` if any node has a date.
6. Validate, then return the `Graph` if there are no errors.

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
| warning | merged edge has conflicting labels or strengths | Names both files; says the `leads_to` label wins |
| warning | `x` given for a dated node in timeline mode | "x is ignored because the date decides where this node sits." |
| warning | node has no date in a timeline graph | "It will be placed between its causes and effects." |
| warning | wiki link to an unknown node | Did-you-mean suggestion |

**Write-back.** `set_position(raw_front_matter, Position) -> String` works as follows:
- It replaces an existing `position:` entry, whether written inline (`{ y: 4 }`, `[10, 4]`) or as a block over several lines.
- If there is none, it inserts one after `date:`, or else after `title:`.
- Every other byte stays the same, including comments, quoting and line endings.
- It writes `{ y: N }` for dated nodes in timeline mode, and `{ x: N, y: N }` otherwise.

## Config / tunables

None.

## Tests

- Every date form in [data-map](../data-map.md#dates), including BCE, mixed-precision ranges, approximate dates, and invalid input.
- Front matter edge cases: missing block, empty block, Windows line endings, Unicode titles.
- Edge merging: duplicates, conflicting labels and strengths, cycles, A↔B.
- One test per diagnostic row above, which checks both the line number and the message.
- Write-back round-trip: the output matches the input byte for byte everywhere except the position line, including files with comments and unusual formatting.

## Changes

- 2026-12-08: `HistDate`: every date form in data-map, BCE without a year 0, mixed-precision ranges, approximate dates, `display()`, `midpoint()`, and suggestions for unreadable dates ([M1](../todo/content-model-m1-parse-and-validate.md)).
- 2026-12-08: Empty crate with `is_test_graph()` and one test ([M0](../roadmap.md)).
- 2026-12-08: Planned. Not yet built ([M1](../todo/content-model-m1-parse-and-validate.md); write-back in [M3](../todo/layout-m3-timeline-and-drag.md)).

## Gotchas

- The Rust YAML crate ecosystem changes often. Keep the YAML crate inside `frontmatter.rs` so it is easy to replace, and record the chosen crate here when M1 pins it.
- Renaming a node file changes its id and breaks links to it. The linter's did-you-mean suggestion is the safety net.
- Write-back must never reserialize YAML, because that would drop authors' comments and formatting.
