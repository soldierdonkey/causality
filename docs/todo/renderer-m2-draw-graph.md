# renderer-m2-draw-graph

Draw the graph with WebGL: nodes with titles, whiskers, curved arrows, camera, picking, hover, level of detail, and the time ruler. Also set up the e2e harness. Positions come from a temporary static placement until M3.

- **Feature:** `renderer` ([doc](../features/renderer.md)); also [app-shell](../features/app-shell.md), [testing](../features/testing.md)
- **Added:** 2026-12-08
- **Progress:** 0/12 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** `_feature-test` and `_stress` (200 nodes) render readably at 60 fps on a typical laptop, and the first e2e test passes.

## Steps

- [ ] `Scene` type and the app's `Scene` builder; temporary placement (x from date, y from `position` or row by order)
- [ ] Camera: pan, cursor-anchored zoom, clamping, `fit()`; native tests
- [ ] SDF node pass, with major, minor, root, greyed and hover styles
- [ ] Text: glyphon + bundled font, two-line wrapping with "…"; add `THIRD_PARTY_NOTICES.md` (if glyphon fails, switch to the Canvas2D atlas and note why)
- [ ] Whisker pass
- [ ] Edges: Bézier strips, arrowheads, strength styles including dashes, trimming at the box border
- [ ] Picking (nodes and edges); native tests
- [ ] Hover highlighting and dimming; DOM tooltips
- [ ] Level of detail: minor nodes become pills
- [ ] Time ruler and gridlines
- [ ] Redraw only when needed; handle WebGL context loss
- [ ] e2e harness: Playwright in `e2e/`, the `test-hooks` feature, first test (graph loads, node count matches); turn on the e2e step in `pages.yml`; update docs

## Files

- `crates/renderer/`
- `crates/app/src/canvas.rs`, `crates/app/src/ruler.rs`, `crates/app/src/tooltip.rs`, `crates/app/src/test_hooks.rs`
- `e2e/`
- `THIRD_PARTY_NOTICES.md`
- `.github/workflows/pages.yml`

## Notes
