# navigation-m5-arrows-and-fly-to

Make arrows and links take readers between nodes: arrow clicks on the canvas and in the overlay margin, the in-overlay lists, wiki links, and the fly-to animation.

- **Feature:** `navigation` ([doc](../features/navigation.md)); also [renderer](../features/renderer.md) (fly-to)
- **Added:** 2026-12-08
- **Progress:** 0/7 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** you can walk the whole of `_feature-test` without closing the overlay.

## Steps

- [ ] Fly-to in the renderer's camera (van Wijk–Nuij, duration by distance, reduced-motion variant)
- [ ] `nav.rs` actions: `open_node`, `frame_edge`, `close`
- [ ] Arrow click on the canvas: frame both nodes, edge stays highlighted with its label pinned
- [ ] Margin clicks: a node opens it; an arrow opens the endpoint that isn't the current node
- [ ] "Caused by" / "Led to" items and wiki links navigate, with a content cross-fade while the camera flies
- [ ] Initial view: `root` or fit-all
- [ ] e2e for each row of the [actions table](../features/navigation.md#how-it-works); update docs and CHANGELOG

## Files

- `crates/app/src/nav.rs`, `crates/app/src/overlay.rs`, `crates/app/src/canvas.rs`
- `crates/renderer/src/camera.rs`

## Notes
