# testing

The test graphs and the end-to-end suite. Unit tests live with each crate and are described in that feature's doc. This doc covers what runs across the whole app.

## Files

- `content/_feature-test/`: uses every feature (23 nodes; BCE nodes in `nodes/bce/`), with `images/test-pattern.png`.
- `content/_feature-test-undated/`: the same features with no dates, so free mode (14 nodes), with its own `images/test-pattern.png`.
- `content/_stress/` (generated, not tracked): from `cg stress`.
- `content/assignment/` (stub): the assignment graph, owned by [publishing](publishing.md).
- `e2e/` (stub): the Playwright suite. `package.json`, `playwright.config.ts`, and `tests/*.spec.ts` (planned).
- `crates/app/src/test_hooks.rs` (planned): `window.__cgTest`, compiled only with the `test-hooks` cargo feature.

## How it works

**Test graphs.** They are reachable by URL and hidden from the landing page unless `?debug` is set.

| Graph | Purpose |
| --- | --- |
| `_feature-test` | **Every feature in one graph** (list below) |
| `_feature-test-undated` | The same features with **no dates**. Checks that free mode takes over when the timeline turns off, and has a renamed `relation`. |
| `_stress` | `cg stress --nodes 200 --minor-ratio 0.8`, for performance and level of detail |
| `assignment` | The real deliverable, and a realistic demo of what students and professors will see. Until the topic is known it holds placeholder content of the target shape: dated, causal, about 20 major and 30 minor nodes, a paragraph-length thesis, and sources. |

**`_feature-test` must contain:**
- every date form: BCE, approximate, year, month and day precision;
- short ranges (whisker hidden) and long ranges (whisker visible), including whiskers that overlap on the same row;
- an undated node in a dated graph;
- major and minor nodes, including minor nodes with no body;
- categories, plus a raw `color`;
- the same edge in both `leads_to` and `caused_by`, including a conflicting label (which raises a warning);
- a cycle, and an A→B with B→A;
- every `strength`;
- `sources`, images, and wiki links in a node body and in the overview;
- a `root` node;
- nodes without positions;
- very long titles.

Where each item is in `_feature-test`:

| Item | Nodes |
| --- | --- |
| Day, month and year precision | `first-event` (`1919-06-28`), `month-precision` (`1929-10`), `second-event` (`1923`) |
| BCE | `caesar-assassinated` (`-44-03-15`), `second-triumvirate` (`43 BCE`), `end-of-the-republic` (`-44..-27`) |
| Approximate | `approximate-year` (`c. 1890`), `approximate-range` (`c. 1890..1900`) |
| Long ranges, overlapping on one row | `first-world-war` (`1914..1918`) and `overlapping-range` (`1916..1925`), both on row 5 |
| Short ranges | `short-range-day` (`1942-08-23..1943-02-02`), `short-range-month` (`1919-01..1919-06`) |
| Undated node in a dated graph | `undated-node` (also the `[x, y]` form) |
| Minor nodes, with and without a body | `approximate-year`, `raw-color` (body); `second-event`, `short-range-month`, `neutral-grey`, `cycle-b`, `cycle-c` (none) |
| Categories, raw color, neither | four categories; `raw-color`; `neutral-grey` |
| Same edge from both ends | `first-world-war` → `first-event` (labels agree); `first-event` → `second-event` (labels conflict: warning) |
| Cycle; A→B and B→A | `cycle-a` → `cycle-b` → `cycle-c` → `cycle-a`; `mutual-a` ↔ `mutual-b` |
| Every strength | weak (`caesar-assassinated`, `cycle-a`), moderate written (`approximate-range`, `cycle-b`), default (`second-triumvirate`, `undated-node`), strong (`first-event`, `cycle-c`) |
| Sources, images, wiki links | `first-event` (two sources, one a Markdown link; an image; links with and without `\|text`); `overview.md` (image and links) |
| Root | `first-event` |
| No position | `approximate-year`, `approximate-range`, `second-event`, `second-triumvirate`, the cycle and others |
| Very long title; non-ASCII title | `very-long-title`; `unicode-title` |
| Node in a subfolder of `nodes/` | the three BCE nodes |

`_feature-test-undated` covers the same items without dates: `{ x, y }`, `[x, y]`, `{ y }` only and no position; categories, a raw color and neither; an edge written only as `caused_by`; a conflicting label (`middle`); a cycle; `mutual-a` ↔ `mutual-b`; every strength; sources, an image and wiki links; root `start-here`; a long title in `nodes/more/`; and `relation` renamed to "Followed by" / "Preceded by".

**Intended warnings.** `cg check` reports these on purpose, and no errors: in `_feature-test`, a conflicting label (`second-event`), an ignored `x` (`x-ignored`) and an undated node (`undated-node`); in `_feature-test-undated`, a conflicting label (`middle`). A new warning in these graphs means something changed.

When a reader-visible feature is added, add coverage here in the same commit ([AGENTS.md](../../AGENTS.md) rule 7).

**Test hooks.** The canvas can't be queried like DOM, so a build with the `test-hooks` feature exposes `window.__cgTest`:
- `nodes()` returns each node's id, screen rectangle, and style flags (greyed, highlighted, pill);
- `edges()` returns each edge's screen midpoint and flags;
- `camera()` returns the camera state;
- `asleep()` reports whether the simulation is asleep.

The tests click on coordinates from these, and check the results through them and the DOM.

**e2e suite.** Playwright runs against `trunk serve --features test-hooks` with the test graphs bundled. The scenarios are listed in each feature doc's Tests section.

**CI.** [publishing](publishing.md)'s workflow runs unit tests, `cg check`, and e2e before every deploy.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `test-hooks` | `crates/app/Cargo.toml` | off | Exposes `window.__cgTest`. Never enabled in the deployed build. |

## Tests

This doc describes the tests.

## Changes

- 2026-12-08: `_feature-test` filled in (every item on the checklist) and `_feature-test-undated` written; both bundle with only their intended warnings ([M1](../todo/content-model-m1-parse-and-validate.md)).
- 2026-12-08: `_feature-test` stub: an overview with a thesis, root, categories and a wiki link; a dated major node with a position, a strong edge and a source; a minor node with a year date and no body ([M0](../roadmap.md)).
- 2026-12-08: Planned. Folders are stubs. Content in [M1](../todo/content-model-m1-parse-and-validate.md), e2e harness in [M2](../todo/renderer-m2-draw-graph.md).

## Gotchas

- e2e is the only JavaScript or TypeScript in the repo. Keep app logic out of it.
- Animation and feel can't be tested automatically, so contributors say what they checked by hand.
