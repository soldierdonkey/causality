# viewer-m4-overlay

The Markdown overlay with the "diving into the node" transition.

- **Feature:** `viewer` ([doc](../features/viewer.md))
- **Added:** 2026-12-08
- **Progress:** 0/8 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** clicking a node opens its overlay with the zoom transition, Esc or an empty-margin click reverses it, and the transition reads as "diving into the node".

## Decisions

Settled on 2026-12-08. Change them here if the plan changes.

| Topic | Decision |
| --- | --- |
| Camera zoom on open | The camera centers the node at `max(current scale, DIVE_SCALE)`, with `DIVE_SCALE = 2.0` (tunable). It never zooms out and stays within `SCALE_MAX`. Replaces "until the node's box roughly fills the area where the panel will sit" in the [viewer doc](../features/viewer.md). |
| Transition driver | Rust drives the camera and the panel frame by frame: each frame sets the camera, then places the panel between the node's current screen rectangle and its final one, as a CSS `transform`. The camera and panel phases still overlap. Closing, or Esc halfway, runs the same function backwards. The geometry is a pure function with unit tests. Replaces "The Rust side sets the start and end states, and CSS does the animation" in the [viewer doc](../features/viewer.md). |
| Map during the transition | The plain background fades in over the map; no blur or `backdrop-filter`. Replaces "dims slightly and blurs" in the [viewer doc](../features/viewer.md). |
| Web links | In bodies and sources, `http`, `https` and `mailto` links open in a new tab with `rel="noopener"`; any other link renders as plain text. |
| Footer list order | By the other node's date, earliest first; undated ones last, by title. |
| Panel width and side margins | Left and right margins have a fixed width (start at 96 px, tunable in `style.css`) and show plain background: no map nodes or arrows. The panel takes all the remaining width and the text fills it, with no maximum width. Refine if issues come up. Replaces the side padding `clamp(24px, 6vw, 96px)` and "the graph stays visible around it" in the [viewer doc](../features/viewer.md). |
| Top and bottom margins | Fixed 32 px (tunable in `style.css`), plain background; a click closes. Replaces the top and bottom padding `clamp(24px, 6vw, 96px)`. |
| Short panel | Any node with an empty body, major or minor: same width, height fits the content, centered vertically. |
| Focus return | Restore the element that had focus before opening, else the page body. |
| Bare `[[id]]` text | The target node's title. |
| Margin clicks | A click on empty margin closes. There are no nodes or arrows to click in the margin. Replaces "a node or arrow navigates" in [decisions](../decisions.md) (Clicks in the overlay margin), the [viewer doc](../features/viewer.md), the [navigation doc](../features/navigation.md) and the margin step of [M5](navigation-m5-arrows-and-fly-to.md); update them all. The navigation doc's "the margins show the map moving" no longer holds either. |
| Connections | Arrow buttons in the side margins, one per connection: causes on the left, effects on the right. The footer lists stay, with titles, edge labels and `relation` headings. |
| Links before M5 | M4 has no navigation between nodes: footer items and wiki links render as plain text, and the arrow buttons (Connections, above) are built in [M5](navigation-m5-arrows-and-fly-to.md), so M4's side margins are empty. The "wiki link navigates" test in the [viewer doc](../features/viewer.md) belongs to M5. Add the arrow buttons to M5's steps. |
| Input while open | The canvas takes no pan, zoom or hover while the overlay is open. |
| Reduced motion and the camera | The camera doesn't move; opening and closing are only the 150 ms crossfade. |

## Steps

- [ ] `markdown.rs`: pulldown-cmark, wiki links (shown as plain text until M5), image paths, HTML escaped, only `http`/`https`/`mailto` links (new tab)
- [ ] Panel layout: header (title, date, category chip, minor tag), body, sources, footer lists with `relation` wording, ordered by date (plain text until M5)
- [ ] Short panel for any node without a body: height fits the content, centered vertically
- [ ] Open sequence: camera centers the node at `max(current scale, DIVE_SCALE)` + panel grown from the node's screen rectangle, both driven per frame from Rust (pure geometry function, unit-tested) + plain background fading in over the map (no blur)
- [ ] Close sequence (reverse), back to the previous camera view
- [ ] Margins: fixed 96 px at the sides and 32 px above and below, plain background; an empty-margin click closes; the canvas takes no input while open
- [ ] Reduced motion (crossfade, camera still); dialog role, focus trap, focus return to the previously focused element
- [ ] e2e: open, close, node without a body, sources, images; check the feel by hand; update docs (including those the Decisions replace) and CHANGELOG

## Files

- `crates/app/src/overlay.rs`, `crates/app/src/markdown.rs`, `crates/app/style.css`
- `crates/app/src/canvas.rs` (click opens, camera per frame, no input while open), `crates/app/src/main.rs`, `crates/app/Cargo.toml` (`pulldown-cmark`)
- `e2e/tests/`

## Notes

- 2026-12-08: Camera zoom on open: considered zooming until the box fills the panel (about 8× on a 1440×900 window, past `SCALE_MAX`), zooming to `SCALE_MAX`, and a moderate dive to 2×. Chose the moderate dive, because only it keeps the map readable in the margin. (The next note removes the map from the side margins; the 2× dive stands.)
- 2026-12-08: Panel width: considered a full-size panel with a narrow text column, a narrower panel with the map at the sides, and two columns. The user chose a variation: fixed plain-background side margins and the widest text box, accepting less view of the surroundings.
- 2026-12-08: Arrow buttons: considered margin buttons replacing the footer lists, margin buttons with the lists kept, and buttons only inside the panel. Chose margin buttons with the lists kept, so edge labels and `relation` headings stay readable.
- 2026-12-08: Transition driver: considered camera then panel in sequence, Rust driving both per frame, and the documented overlap with a CSS animation. Chose per-frame Rust, because only it keeps one continuous motion with the panel attached to the moving node.
- 2026-12-08: Links before M5: considered plain text with the arrow buttons moved to M5, disabled controls, and basic instant navigation. Chose plain text, which avoids throwaway work and dead-looking controls. How the arrow buttons handle many connections is left for M5.
