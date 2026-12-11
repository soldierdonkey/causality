# testing

The test graphs and the end-to-end suite. Unit tests live with each crate and are described in that feature's doc. This doc covers what runs across the whole app.

## Files

- `content/_feature-test/`: uses every feature (24 nodes; BCE nodes in `nodes/bce/`), with `images/test-pattern.png`.
- `content/_feature-test-undated/`: the same features with no dates, so free mode (14 nodes), with its own `images/test-pattern.png`.
- `content/_stress/` (generated, not tracked): from `cg stress`. Its random raw colors can trigger the contrast warning; that is expected there.
- `content/assignment/`: the assignment graph (the causes of the American Civil War), owned by [publishing](publishing.md).
- `e2e/package.json`, `e2e/package-lock.json`: the suite's only dependency, `@playwright/test` (pinned), and the scripts `build`, `e2e` and `test`.
- `e2e/playwright.config.ts`: Chromium with SwiftShader, `baseURL`, and the `webServer` that serves the build.
- `e2e/serve.mjs`: a static file server for `crates/app/dist-e2e/` (no dependencies).
- `e2e/tests/hooks.ts`: typed access to `window.__cgTest`, `openGraph()` (the sidebar is collapsed unless `{ sidebar: true }`, so the canvas fills the window; `{ hash }` opens a deep link), and small helpers (`openNode()` clicks a node and waits for its overlay; `overlayPhase()`; `bundle()` reads a graph's JSON; `canvasLeft()`).
- `e2e/tests/graph.spec.ts`: the M2 scenarios (below).
- `e2e/tests/drag.spec.ts`: dragging ([layout](layout.md#tests)).
- `e2e/tests/persistence.spec.ts`: the saved layout and the download ([persistence](persistence.md#tests)).
- `e2e/tests/overlay.spec.ts`: the node overlay ([viewer](viewer.md#tests)).
- `e2e/tests/navigation.spec.ts`: arrow clicks, arrow buttons, links, fly-to ([navigation](navigation.md#tests)).
- `e2e/tests/sidebar.spec.ts`, `e2e/tests/index.spec.ts`: the sidebar and its index ([sidebar](sidebar.md#tests)).
- `e2e/tests/accessibility.spec.ts`: keyboard walkthrough, text contrast, reduced motion ([accessibility](accessibility.md#tests)).
- `e2e/tests/filters.spec.ts`: filters and greying ([filters](filters.md#tests)).
- `e2e/tests/routing.spec.ts`: deep links, Back and Forward, the landing page ([navigation](navigation.md#tests)).
- `e2e/tests/zip.ts`: reads the downloaded zip with `node:zlib`, so the suite needs no zip library.
- `crates/app/src/test_hooks.rs`: `window.__cgTest`, compiled only with the `test-hooks` cargo feature.
- `crates/app/dist-e2e/` (generated, not tracked): the e2e build.

## How it works

**Test graphs.** They are reachable by URL and hidden from the landing page unless `?debug` is set.

| Graph | Purpose |
| --- | --- |
| `_feature-test` | **Every feature in one graph** (list below) |
| `_feature-test-undated` | The same features with **no dates**. Checks that free mode takes over when the timeline turns off, has a renamed `relation`, and sets `watermark: false`. |
| `_stress` | `cg stress --nodes 200 --minor-ratio 0.8`, for performance and level of detail |
| `assignment` | The real deliverable, and a realistic demo of what students and professors will see. The causes of the American Civil War: dated, causal, 15 major and 30 minor nodes, a paragraph-length thesis, and sources on every node. `sidebar.spec.ts` checks its shape. |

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
- very long titles;
- two authored positions that overlap.

Where each item is in `_feature-test`:

| Item | Nodes |
| --- | --- |
| Day, month and year precision | `first-event` (`1919-06-28`), `month-precision` (`1929-10`), `second-event` (`1923`) |
| BCE | `caesar-assassinated` (`-44-03-15`), `second-triumvirate` (`43 BCE`), `end-of-the-republic` (`-44..-27`) |
| Approximate | `approximate-year` (`c. 1890`), `approximate-range` (`c. 1890..1900`) |
| Long ranges, overlapping on one row | `first-world-war` (`1880..1918`) and `overlapping-range` (`1910..1940`), both on row 5. The BCE nodes stretch the span to 2,000 years, so a range needs decades to be wider than its box. |
| Overlapping authored positions | `same-spot`, written on the row and date of `mutual-a` (warning; it is moved) |
| Short ranges | `short-range-day` (`1942-08-23..1943-02-02`), `short-range-month` (`1919-01..1919-06`) |
| Undated node in a dated graph | `undated-node` (also the `[x, y]` form) |
| Minor nodes, with and without a body | `approximate-year`, `raw-color` (body; its color is pale on purpose, for the contrast warning); `second-event`, `short-range-month`, `neutral-grey`, `cycle-b`, `cycle-c` (none) |
| Categories, raw color, neither | four categories; `raw-color`; `neutral-grey` |
| Same edge from both ends | `first-world-war` → `first-event` (labels agree); `first-event` → `second-event` (labels conflict: warning) |
| Cycle; A→B and B→A | `cycle-a` → `cycle-b` → `cycle-c` → `cycle-a`; `mutual-a` ↔ `mutual-b` |
| Every strength | weak (`caesar-assassinated`, `cycle-a`), moderate written (`approximate-range`, `cycle-b`), default (`second-triumvirate`, `undated-node`), strong (`first-event`, `cycle-c`) |
| Sources, images, wiki links | `first-event` (two sources, one a Markdown link; an image; links with and without `\|text`); `overview.md` (image and links) |
| Links and raw HTML in a body | `first-event`, "Markdown in the viewer": a web link and a mail link, two links that must show as plain text (`javascript:` and a relative one), raw `<b>`, a bare wiki link, wiki-link syntax in code |
| Node with no body, major and minor | `mutual-b` (major); `second-event`, `cycle-b` and others (minor) |
| Root | `first-event` |
| Wiki links that carry the reader across the graph | `first-world-war` → `cycle-a`, `mutual-a`; `mutual-a` → `caesar-assassinated`; `caesar-assassinated` → `undated-node` (which leads to `month-precision`). Together with the edges, every node of the walk in `navigation.spec.ts` is reachable without closing the overlay. |
| No position | `approximate-year`, `approximate-range`, `second-event`, `second-triumvirate`, the cycle and others |
| Very long title; non-ASCII title | `very-long-title`; `unicode-title` |
| Node in a subfolder of `nodes/` | the three BCE nodes |

`_feature-test-undated` covers the same items without dates: `{ x, y }`, `[x, y]`, `{ y }` only and no position; categories, a raw color and neither; an edge written only as `caused_by`; a conflicting label (`middle`); a cycle; `mutual-a` ↔ `mutual-b`; every strength; sources, an image and wiki links; root `start-here`; a long title in `nodes/more/`; `relation` renamed to "Followed by" / "Preceded by", and `watermark: false`.

**Intended warnings.** `cg check` reports these on purpose, and no errors: in `_feature-test`, a conflicting label (`second-event`), an ignored `x` (`x-ignored`), an undated node (`undated-node`), an overlap (`same-spot`) and a pale `color` (`raw-color`, which `cg check` says is hard to see); in `_feature-test-undated`, a conflicting label (`middle`). A new warning in these graphs means something changed.

When a reader-visible feature is added, add coverage here in the same commit ([AGENTS.md](../../AGENTS.md) rule 7).

**Test hooks.** The canvas can't be queried like DOM, so a build with the `test-hooks` feature exposes `window.__cgTest`, an object of functions that return plain data:
- `ready()` is true once a frame has been drawn, and `frames()` counts the frames drawn;
- `nodes()` returns each node's `id`, `title`, screen rectangle (`x`, `y`, `w`, `h`, CSS pixels from the canvas's top-left, which is the window's left edge only while the sidebar is collapsed), world center (`wx`, `wy`), `kind`, `emphasis` (`normal`, `hovered`, `lit`, `dimmed`), `greyed`, `pill` and `truncated`;
- `edges()` returns each edge's `source`, `target`, the screen midpoint of its curve (`x`, `y`; null if not drawn), `emphasis` and `greyed` (by a filter, or because an end is);
- `camera()` returns `{ x, y, scale }`, and `hovered()` what the pointer is over;
- `asleep()` reports whether the layout simulation is asleep, and `flying()` whether the camera is flying to a new view;
- `pinned()` returns the `source` and `target` ids of the arrow a click pinned, or null.

The tests point at coordinates from these, and check the results through them and the DOM.

**e2e suite.** Playwright, Chromium only, with WebGL through SwiftShader (`--use-angle=swiftshader --enable-unsafe-swiftshader`), so it runs the same on a laptop and on CI. That limits what is tested automatically, not where the app runs; Firefox and WebKit projects can be added later. It runs against a **static release build**, never `trunk serve`, so it tests what readers get:
1. Bundle the graphs with the test graphs: `cargo run -p cg -- stress --out content/_stress` and `cargo run -p cg -- bundle content --out crates/app/graphs --include-tests` (from the repo root).
2. In `e2e/`: `npm ci` and `npx playwright install chromium` once, then `npm run e2e`. That runs `npm run build` (`trunk build --release --features test-hooks --dist dist-e2e` in `crates/app/`), then `playwright test`. `npm test` reruns the tests without rebuilding.
3. Playwright's `webServer` starts `node serve.mjs ../crates/app/dist-e2e 4173` and waits for `graphs/index.json`.

Scenarios (`tests/graph.spec.ts`; each feature doc's Tests section lists its own):
- every node and edge of the bundle is drawn, for `_feature-test`, `_feature-test-undated` and `_stress`;
- with no hash, the only visible graph is shown; an unknown graph shows a message;
- drag pans by the pointer's movement; the wheel zooms and keeps the node under the cursor in place;
- hovering a node lights exactly its direct neighbours and the edges to them, dims the rest, and leaving clears it;
- a cut-off title and an edge label appear as tooltips, and a title that fits has none;
- dated graphs have a ruler, undated ones don't;
- an idle page draws no frames, and a zoom draws again;
- after `WEBGL_lose_context` loses and restores the context, the graph is drawn again;
- `?debug` shows the frame readout;
- dragging, the saved layout and the download (`drag.spec.ts`, `persistence.spec.ts`; see [layout](layout.md#tests) and [persistence](persistence.md#tests));
- the node overlay: opening, closing, the Markdown rules, short panels, reduced motion, focus (`overlay.spec.ts`; see [viewer](viewer.md#tests));
- the sidebar, filters, index and routing (`sidebar.spec.ts`, `filters.spec.ts`, `index.spec.ts`, `routing.spec.ts`);
- keyboard-only use, text contrast and reduced motion (`accessibility.spec.ts`; see [accessibility](accessibility.md#tests)).

`openGraph()` goes through `about:blank` to open each graph in a fresh load, and sets the sidebar's collapse state in localStorage first.

**CI.** [publishing](publishing.md)'s workflow runs unit tests, `cg check`, and e2e before every deploy.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `test-hooks` | `crates/app/Cargo.toml` | off | Exposes `window.__cgTest`. Never enabled in the deployed build. |
| port | `e2e/playwright.config.ts` | 4173 | Where `serve.mjs` serves the e2e build |

## Tests

This doc describes the tests.

## Changes

- 2026-12-08: Sidebar, filters, index and routing scenarios (about 40 in four files), the `greyed` field on `edges()`, and an `assignment` shape check ([M6](../roadmap.md)). `openGraph()` collapses the sidebar by default so the older scenarios keep their geometry. The whole suite (92) passes locally on the release build.
- 2026-12-08: Navigation scenarios (16, `navigation.spec.ts`), the hooks `flying()` and `pinned()`, and wiki links in `first-world-war`, `mutual-a` and `caesar-assassinated` that join the test graph's separate groups ([M5](../roadmap.md)). `overlay.spec.ts` now clicks the margin away from the arrow buttons. The whole suite passes locally on the release build.
- 2026-12-08: Overlay scenarios (13), and `first-event` gained a "Markdown in the viewer" section; 36 in all, 36/36 locally on the release build ([M4](../roadmap.md)). The "press that barely moves" drag scenario now expects the click to open the node.
- 2026-12-08: Drag, saved-layout and download scenarios; 23 in all, 23/23 locally ([M3](../roadmap.md)).
- 2026-12-08: e2e harness: Playwright (Chromium + SwiftShader) against a static release build with `test-hooks`, `window.__cgTest`, 12 scenarios; runs in `pages.yml` before the deploy. Locally 12/12 pass, and 36/36 with `--repeat-each 3` ([M2](../roadmap.md)).
- 2026-12-08: `_feature-test` filled in (every item on the checklist) and `_feature-test-undated` written; both bundle with only their intended warnings ([M1](../roadmap.md)).
- 2026-12-08: `_feature-test` stub: an overview with a thesis, root, categories and a wiki link; a dated major node with a position, a strong edge and a source; a minor node with a year date and no body ([M0](../roadmap.md)).
- 2026-12-08: Planned. Folders are stubs. Content in [M1](../roadmap.md), e2e harness in [M2](../roadmap.md).

## Gotchas

- e2e is the only JavaScript or TypeScript in the repo. Keep app logic out of it.
- The release build runs `wasm-opt`, which Trunk downloads on first use; a first local `npm run e2e` takes a few minutes.
- Going from `#/a` to `#/b` with `page.goto` is a hash change, which reloads the app into the other graph asynchronously; use `openGraph()`, which waits for the first frame.
- A scenario that clicks and sends a key in the same instant races the router, which opens the overlay on `hashchange`; wait for the overlay (or `flying()`) first.
- Animation and feel can't be tested automatically, so contributors say what they checked by hand.
