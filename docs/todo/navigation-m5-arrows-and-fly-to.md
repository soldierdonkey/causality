# navigation-m5-arrows-and-fly-to

Make arrows and links take readers between nodes: arrow clicks on the canvas, the arrow buttons in the overlay's side margins, the in-overlay lists, wiki links, and the fly-to animation.

- **Feature:** `navigation` ([doc](../features/navigation.md)); also [renderer](../features/renderer.md) (fly-to)
- **Added:** 2026-12-08
- **Progress:** 0/7 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** you can walk the whole of `_feature-test` without closing the overlay.

## Decisions

Settled on 2026-12-08. Change them here if the plan changes.

| Topic | Decision |
| --- | --- |
| Camera during in-overlay navigation | The camera still flies to the new node (van Wijk–Nuij), but with a short capped duration (about 400 ms, a tunable in `camera.rs`), running in parallel with the content cross-fade so both finish together. |
| Map behind the overlay | Not shown. The margins stay plain background, so the flight is not visible. |
| Where closing returns to | The last node. Closing zooms out from the node the reader ended on, with no saved pre-open camera view. Deep links behave the same. |
| Many connections | In each side margin the arrow buttons form a vertically centered column that scrolls (thin scrollbar) when taller than the panel. No cap and no "+N" button. Each button shows an arrow and the connected node's title (two lines, ellipsis). On hover or focus a tooltip shows the full title and the edge label. Buttons are in tab order. The footer lists stay the full reference. |
| Initial view | `root` if `overview.md` sets one, otherwise the whole graph fitted to the view (already stated in [navigation](../features/navigation.md#how-it-works)). |

## Steps

- [ ] Fly-to in the renderer's camera (van Wijk–Nuij, duration by distance, capped at about 400 ms for in-overlay hops, reduced-motion variant)
- [ ] `nav.rs` actions: `open_node`, `frame_edge`, `close`
- [ ] Arrow click on the canvas: frame both nodes, edge stays highlighted with its label pinned
- [ ] Arrow buttons in the overlay's side margins, one per connection (causes left, effects right); each opens that node
- [ ] "Caused by" / "Led to" items and wiki links navigate, with a content cross-fade while the camera flies
- [ ] Initial view: `root` if set, otherwise fit-all
- [ ] e2e for each row of the [actions table](../features/navigation.md#how-it-works); update docs and CHANGELOG

## Files

- `crates/app/src/nav.rs`, `crates/app/src/overlay.rs`, `crates/app/src/canvas.rs`, `crates/app/style.css` (arrow buttons)
- `crates/renderer/src/camera.rs`

## Notes

- 2026-12-08: Fly-to behind the overlay: considered keeping it uncapped and hidden, a cross-fade with a camera jump, and a short capped fly-to. The user chose the capped fly-to in parallel with the cross-fade, and no map behind the overlay (it would distract).
- 2026-12-08: Where closing returns to: considered the last node, the pre-open view, and the last node kept in view. Chose the last node, because it needs no saved state, works for deep links, and the reader's focus is where they ended.
- 2026-12-08: Many connections: considered a scrollable stack with title tooltips, a cap with a "+N more" button, and arrow-only buttons. Chose the scrollable stack: no cap to tune, no second interaction pattern, and hubs are rare.
