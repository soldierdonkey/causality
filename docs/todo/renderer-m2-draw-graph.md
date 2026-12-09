# renderer-m2-draw-graph

Draw the graph with WebGL: nodes with titles, whiskers, curved arrows, camera, picking, hover, level of detail, and the time ruler. Also set up the e2e harness. Positions come from a temporary static placement until M3.

- **Feature:** `renderer` ([doc](../features/renderer.md)); also [app-shell](../features/app-shell.md), [testing](../features/testing.md)
- **Added:** 2026-12-08
- **Progress:** 11/12 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** `_feature-test` and `_stress` (200 nodes) render readably at 60 fps on a typical laptop, and the first e2e test passes.

## Decisions

Settled on 2026-12-08. Change them here if the plan changes.

| Topic | Decision |
| --- | --- |
| Title text | Canvas2D glyph atlas: Rust lays out titles with `measureText` and draws them into a texture atlas at 1×, 2× and 4× of the base size; a textured-quad pass in the renderer samples it with mipmaps. No glyphon. Lives in `crates/renderer/src/text.rs` behind the `TextRenderer` trait, web-sys gated to `wasm32` with a native stub. Atlas rebuilt on context restore. |
| e2e target | `trunk build --release --features test-hooks --dist dist-e2e` (from `crates/app/`), served statically by Playwright's `webServer`; an npm `e2e` script wraps both. `crates/app/dist-e2e/` is generated and git-ignored. Never use `trunk serve`. |
| e2e browsers | Chromium only, WebGL via SwiftShader (`--use-angle=swiftshader --enable-unsafe-swiftshader`). This limits what is tested automatically, not where the app runs; Firefox and WebKit projects can be added later. |
| Graph choice before routing | Read `#/<graph>` once on load; no hash → the first graph in `graphs/index.json`. M6's router replaces it with the same URL shape. |
| Temporary placement home | `cg-layout`, behind the M3 API: stub `LayoutState::new(&graph)`, `positions()`, `whiskers()`. M3 replaces only the internals. |
| Temporary placement rules | Dated x: linear, scaled so the full date span gives about 200 world units per node (clamped), centered on `midpoint()`. Undated nodes (both modes): x = edge depth × 2 node widths. y: `position.y` in cells, else the next free row in file order. |
| Hover scope | Direct neighbours: the hovered node, its 1-hop causes and effects, and the edges between them stay lit; everything else dims. |
| Edge tessellation | Hand-rolled: sample each quadratic Bézier at about 16–32 points, extrude along the normal, store arc length per vertex for dashes. No lyon. |
| Level-of-detail fade | Driven by zoom: minor-node title opacity is a smooth function of camera scale across a band around `LOD_MINOR_SCALE`. No timer, so no extra redraws. |
| 60 fps check | A DOM fps / frame-time readout shown only with `?debug`. Pan and zoom continuously on `_stress`; record the figure and the machine in the renderer doc's Changes. |
| Node tooltip | Shown only when the title was cut off with "…" or the node is a pill, after about 300 ms of hover. Edge tooltips (the label) always appear after the same delay. |
| Font | Source Sans 3 (OFL), self-hosted woff2, regular and bold, in `crates/app/fonts/`, loaded with `@font-face` and shared by the canvas titles and the DOM UI. The atlas is built after `document.fonts.load`. The license goes in `THIRD_PARTY_NOTICES.md`. |

## Steps

- [x] `Scene` type and the app's `Scene` builder; fetch `graphs/index.json` and pick the graph from `#/<graph>` (else the first); temporary placement in `cg-layout` behind the M3 API (rules in Decisions)
- [x] Camera: pan, cursor-anchored zoom, clamping, `fit()`; native tests
- [x] SDF node pass, with major, minor, root, greyed and hover styles
- [x] Text: Canvas2D glyph atlas (1×, 2×, 4×) behind `TextRenderer`, two-line wrapping with "…" measured with `measureText`; textured-quad pass. Self-host Source Sans 3 (regular, bold) via `@font-face`; build the atlas after `document.fonts.load`; add `THIRD_PARTY_NOTICES.md`
- [x] Whisker pass
- [x] Edges: hand-rolled quadratic Bézier strips (arc length per vertex), arrowheads, strength styles including dashes, trimming at the box border
- [x] Picking (nodes and edges); native tests
- [x] Hover highlighting (1-hop neighbours) and dimming; DOM tooltips (node title only when truncated or a pill; ~300 ms delay)
- [x] Level of detail: minor nodes become pills, faded by zoom across a band
- [x] Time ruler and gridlines
- [x] Redraw only when needed; handle WebGL context loss (rebuild the text atlas too); `?debug` fps readout
- [ ] e2e harness: Playwright in `e2e/` (Chromium + SwiftShader, static server over `dist-e2e/`, npm `e2e` script), the `test-hooks` feature, first test (graph loads, node count matches); git-ignore `crates/app/dist-e2e/`; turn on the e2e step in `pages.yml`; update docs (testing still says `trunk serve`; renderer, app-shell and feature-map still name glyphon, lyon and `crates/renderer/fonts/`)

## Files

- `crates/renderer/`
- `crates/layout/src/lib.rs` (temporary placement)
- `crates/app/src/main.rs`, `crates/app/style.css`, `crates/app/index.html`, `crates/app/fonts/`
- `crates/app/src/canvas.rs`, `crates/app/src/ruler.rs`, `crates/app/src/tooltip.rs`, `crates/app/src/test_hooks.rs`
- `e2e/`
- `THIRD_PARTY_NOTICES.md`
- `.github/workflows/pages.yml`, `.gitignore`

## Notes

- 2026-12-08: Title text: considered glyphon (needs wgpu 30; 0.12 is the latest and we use wgpu 31), a build-time MSDF atlas, a DOM title layer, and a Canvas2D atlas. Chose the Canvas2D atlas: no wgpu version coupling, browser font rendering that matches the DOM UI, and MSDF stays a later upgrade behind `TextRenderer`.
- 2026-12-08: e2e target: considered `trunk serve` (the old doc), a static release build with test hooks, and a static debug build. Chose the static release build, because e2e should test what readers get and it runs faster and more reliably in CI. Chromium only for now.
