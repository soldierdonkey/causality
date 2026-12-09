# navigation-m5-arrows-and-fly-to

Make arrows and links take readers between nodes: arrow clicks on the canvas, the arrow buttons in the overlay's side margins, the in-overlay lists, wiki links, and the fly-to animation.

- **Feature:** `navigation` ([doc](../features/navigation.md)); also [renderer](../features/renderer.md) (fly-to)
- **Added:** 2026-12-08
- **Progress:** 0/7 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** you can walk the whole of `_feature-test` without closing the overlay.

## Open questions

Raised by [viewer-m4-overlay](viewer-m4-overlay.md), which made the overlay margins plain background. Run `/resolve` on this plan before starting.

- **Many connections:** how do the arrow buttons behave when a node has more than a few (a tall stack, scrolling, a cap)? What do they show on hover or focus (title, edge label)?
- **Fly-to behind the overlay:** the camera now moves behind plain margins, so the fly-to can't be seen while the overlay is open. Is it kept (so closing returns to the new node), or replaced by a plain cross-fade with a camera jump?
- **Where closing returns to:** after several hops, does closing return to the view from before the first open, or to the last node?

## Steps

- [ ] Fly-to in the renderer's camera (van Wijk–Nuij, duration by distance, reduced-motion variant)
- [ ] `nav.rs` actions: `open_node`, `frame_edge`, `close`
- [ ] Arrow click on the canvas: frame both nodes, edge stays highlighted with its label pinned
- [ ] Arrow buttons in the overlay's side margins, one per connection (causes left, effects right); each opens that node
- [ ] "Caused by" / "Led to" items and wiki links navigate, with a content cross-fade while the camera flies
- [ ] Initial view: `root` or fit-all
- [ ] e2e for each row of the [actions table](../features/navigation.md#how-it-works); update docs and CHANGELOG

## Files

- `crates/app/src/nav.rs`, `crates/app/src/overlay.rs`, `crates/app/src/canvas.rs`, `crates/app/style.css` (arrow buttons)
- `crates/renderer/src/camera.rs`

## Notes
