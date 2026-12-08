# testing

The test graphs and the end-to-end suite. Unit tests live with each crate and are described in that feature's doc. This doc covers what runs across the whole app.

## Files

- `content/_feature-test/` (stub): uses every feature. Holds `overview.md` and two nodes (`first-event`, `second-event`) until M1 fills it in.
- `content/_feature-test-undated/` (stub): free mode.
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

- 2026-12-08: `_feature-test` stub: an overview with a thesis, root, categories and a wiki link; a dated major node with a position, a strong edge and a source; a minor node with a year date and no body ([M0](../todo/general-m0-scaffold.md)).
- 2026-12-08: Planned. Folders are stubs. Content in [M1](../todo/content-model-m1-parse-and-validate.md), e2e harness in [M2](../todo/renderer-m2-draw-graph.md).

## Gotchas

- e2e is the only JavaScript or TypeScript in the repo. Keep app logic out of it.
- Animation and feel can't be tested automatically, so contributors say what they checked by hand.
