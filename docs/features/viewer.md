# viewer

The overlay that shows a node's Markdown. Clicking a node opens it as if the camera dived into the node: the camera zooms to the node while a panel grows out of the node's box. Esc, ✕ or a click on the empty margin plays it backwards. The viewer is read-only.

## Files

- `crates/app/src/overlay.rs`: the `Overlay` component (a native modal `<dialog>`), the `Handle` that opens and closes it, the frame-by-frame driver, and the arrow buttons and links that start [navigation](navigation.md).
- `crates/app/src/nav.rs`: the actions the overlay's links call ([navigation](navigation.md)).
- `crates/app/src/dive.rs`: the transition's geometry as a pure function, `pose(&Dive, p)`; `dive_camera`; the constants.
- `crates/app/src/panel.rs`: `Panel`, the plain data the overlay shows for one node, built from the `Graph` by `build`; the footer lists' order.
- `crates/app/src/markdown.rs`: pulldown-cmark → HTML, with the link and wiki-link rules below. The [sidebar](sidebar.md) uses it too, for the essay.
- `crates/app/style.css`: the `.overlay*` rules, `--paper`, `--overlay-side`, `--overlay-vertical`.
- `crates/app/src/canvas.rs`: a click on a node opens it (`Handle::open`); `set_modal` stops the canvas taking input while the overlay is open; `draw_now` draws a frame for the driver.
- `crates/app/src/main.rs`, `crates/app/Cargo.toml` (`pulldown-cmark`; web-sys features `DomRect`, `KeyboardEvent`, `MediaQueryList`, `Node`, `NodeList`): the wiring.
- `content/_feature-test/nodes/first-event.md` (the "Markdown in the viewer" section), `e2e/tests/overlay.spec.ts`, `e2e/tests/hooks.ts`: the tests ([testing](testing.md)).

## How it works

**Open sequence**, 450 ms (`DURATION_MS`). `Handle::open(node)` records the camera the reader had, works out the camera that centers the node at `max(current scale, DIVE_SCALE)` (never zooming out, never past `SCALE_MAX`), builds the `Panel`, and shows the `<dialog>`. Then each animation frame the driver advances a progress `p` (0 closed, 1 open), calls `dive::pose(…, p)`, and applies the result:

| `p` (≈ ms) | What changes |
| --- | --- |
| 0–0.67 (0–300) | The camera moves from the old view to the node, ease-in-out; the scale changes by a constant factor per step, so the zoom looks even |
| 0.2–0.9 | The plain page background fades in over the map; no blur |
| 0.25–0.4 | The panel appears over the node, at the node's current screen rectangle, in the node's color |
| 0.4–1 (180–450) | The panel grows from the node's screen rectangle to its resting rectangle (ease-out) and its color turns to `PAPER` |
| 0.7–1 | The content fades in |

The panel is laid out by CSS at its resting rectangle; each frame it is moved onto the node's rectangle with a CSS `transform` (`translate` and `scale` from its top-left corner), and `border-radius` is set so the corners stay round on screen. The driver reads the resting rectangle from the DOM each frame (`offsetLeft`, `offsetTop`, `offsetWidth`, `offsetHeight`, which ignore transforms), so a window resize mid-transition is handled. The node's rectangle is read from the scene each frame, so the panel stays attached to the node while the camera moves.

Each frame sets the camera, draws the canvas (`canvas::draw_now`), and sets the panel styles in the same animation frame, so they never differ by a frame. When the transition ends, the driver removes the inline styles and the stylesheet decides again.

**Closing** (Esc, ✕, or a click on empty margin) runs `p` downwards through the same function, from wherever it has got to, so closing or reopening halfway retraces the motion. It ends on exactly the camera the reader had before opening. Frames longer than `MAX_FRAME_MS` (250) count as 250 ms, so a slow machine takes about as long, and a hidden tab doesn't jump to the end in one step. Then the dialog closes, the canvas takes input again, and focus returns to the index entry the reader opened it from, else to the canvas area ([sidebar](sidebar.md)).

**Reduced motion** (`prefers-reduced-motion: reduce`, read each time a node opens): the camera doesn't move; the backdrop, panel and content crossfade over `REDUCED_DURATION_MS` (150).

**Panel layout.** The dialog covers the canvas area (`left: var(--canvas-left)`), so the [sidebar](sidebar.md) stays visible beside it. The panel fills a frame with fixed margins of `--overlay-side` (96 px) on the left and right and `--overlay-vertical` (32 px) above and below, over a plain-background backdrop: no map nodes or arrows show in the margins. **In a graph with a timeline** the [time ruler](app-shell.md) stays visible along the top and the panel starts `--overlay-vertical` below it (`--overlay-top` = `--ruler-height`, set by `data-dated` on the dialog). The ruler keeps following the camera while it dives, so its date marks go from decades to years or months, which makes the jump read as a jump through time; its background goes from 90% to fully opaque with the backdrop, so the map doesn't show through it. The text fills the panel's width, with no maximum. A thin bar in the node's color runs along the top. From top to bottom:
1. The title, then the date in readable form, a category chip (the category name with a dot in the node's color), and a "Minor" tag for minor nodes.
2. The rendered Markdown body, if any.
3. **Sources**, if any.
4. A footer with **← Caused by** and **Led to →** lists, each shown only if it has items. The headings come from `relation` in `overview.md` ([data-map](../data-map.md#overviewmd)). Each item is a button that opens the other node, with the edge label beside it. They are ordered by the other node's date, earliest first, undated ones last by title.

**Arrow buttons.** In the side margins, one per connection, in the order of the footer lists: causes on the left, effects on the right. Each column is vertically centered in the panel's frame and scrolls (thin scrollbar) when it is taller; there is no cap. A button shows an arrow and the other node's title cut to two lines. Hover or focus shows a tooltip with the full title and the edge label (`.overlay-arrow-tip`, positioned by Rust from the button's rectangle, because the scrolling column would clip it). The buttons are in tab order after the panel's own controls and fade with the content. Activating one opens that node ([navigation](navigation.md)). The columns take clicks; the rest of the margin still closes the overlay.

The panel scrolls inside itself when the content is taller than the window. **Short panel:** a node with an empty body, major or minor, gets the same width, a height that fits its content, and is centered vertically; the empty space around it is margin, so a click there closes.

**Markdown** (`markdown.rs`):
- pulldown-cmark renders CommonMark, with tables and strikethrough.
- Raw HTML is escaped and shown as text.
- Only `http`, `https` and `mailto` links stay links; they open in a new tab with `rel="noopener"`. Any other link (`javascript:`, `ftp:`, a relative path) is shown as its text.
- Wiki links `[[id]]` and `[[id|text]]` to a node that exists are links (`a.wiki-link`, `data-node`) that open that node ([navigation](navigation.md)): the given text, else the target node's title. Inside another link, or to an unknown id, they are text: the given text, else the id. They are left alone inside code.
- Headings move down one level, since the node's title is the page's `h1`.
- Image paths have already been rewritten by `cg bundle`; images are limited to the panel's width.
- Each source is rendered as one line of inline Markdown.

**Clicks in the margin:** a click on empty margin closes the overlay. There are no map nodes or arrows in the margin to click ([decisions](../decisions.md)), only the arrow buttons, which don't close it. A press that starts inside the panel doesn't close it, even if it ends in the margin (selecting text).

**Opening another node while open** (a hop, [navigation](navigation.md)): the content and the arrow buttons cross-fade over 400 ms while the camera flies to the new node. `Handle::open` does both: it dives when closed and hops when open.

**Input while open.** The canvas takes no pan, zoom, drag or hover: opening clears the hover lighting, the tooltip and any press, and `CanvasState::modal` makes the pointer handlers return early. The modal `<dialog>` also makes the page behind it inert.

**Accessibility.** The panel is a native modal `<dialog>` (role `dialog`, `aria-modal`), labelled by the title. The browser sends Esc as a `cancel` event, which starts the closing transition instead of closing at once. Focus moves to the panel when it opens. Tab and Shift+Tab wrap inside the dialog (`Handle::keep_focus_inside`), because the browser would otherwise let focus leave a modal dialog for its own controls.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `DIVE_SCALE` | `dive.rs` | 2.0 | The camera zooms to at least this scale when a node opens |
| `DURATION_MS` / `REDUCED_DURATION_MS` | `dive.rs` | 450 / 150 | How long opening or closing takes |
| `CAMERA_END`, `PANEL_START`, `PANEL_SHOW`, `CONTENT_START`, `BACKDROP` | `dive.rs` | 300/450, 180/450, 0.25, 0.7, 0.2–0.9 | The phases of `p` above |
| `PANEL_RADIUS_PX`, `PAPER` | `dive.rs` | 8, `#fffdf9` | The panel's corners and final color. `PAPER` matches `--paper` in `style.css`. |
| `MAX_FRAME_MS` | `overlay.rs` | 250 | The longest gap between frames that counts as time passing |
| `--overlay-side` / `--overlay-vertical` | `style.css` | 96 px / 32 px | Margins around the panel |
| `--ruler-height` | `style.css` | 1.75rem | The ruler strip the panel starts below in a dated graph. Matches `.ruler`. |

## Tests

- Unit: `dive.rs` (the dive camera never zooms out or past `SCALE_MAX`; closed and open states; the panel starts on the node and follows it while the camera moves; the zoom is even; reduced motion keeps the camera), `markdown.rs` (HTML escaped, link rules, wiki links, images, headings), `panel.rs` (date, body, sources, short panel, footer order, `relation` headings).
- e2e (`overlay.spec.ts`): open by click, with the camera centered on the node at `max(scale, 2)`; Esc, ✕, and clicks left, right, above and below the panel close it and restore the camera exactly; a click inside doesn't close; sources, both lists, the image; web and mail links in a new tab, other links and raw HTML as text, a bare wiki link as the node's title; short panels for a major and a minor node without a body (centered, full width); no input while open; closing halfway through opening; the transition's samples (scale and panel width never go backwards, ends at the resting state); reduced motion; focus return; Tab stays inside; the ruler stays above the panel in a dated graph and its marks change, and the panel starts at 32 px without one; renamed `relation` headings (`_feature-test-undated`); the 200-node `_stress` graph.
- Navigation from the panel (arrow buttons, footer items, wiki links, the hop) is tested in `navigation.spec.ts` ([navigation](navigation.md#tests)). `overlay.spec.ts` clicks the margin at the top, away from the arrow buttons.
- Opening by deep link, and the overlay beside the sidebar, are tested in `routing.spec.ts` and `sidebar.spec.ts`.
- By hand: the transition reads as "diving into the node" and the reverse returns to the same view. See Changes for what has been checked.

## Changes

- 2026-12-08: The overlay sits over the canvas area beside the sidebar, opens from the URL (deep links), and returns focus to the canvas area or the index entry ([M6](../todo/sidebar-m6-sidebar-filters-routing.md)). Checked: e2e; screenshot with a node open beside the sidebar.
- 2026-12-08: Arrow buttons in the side margins, footer items as buttons, wiki links as links, and opening another node while open (the hop) added with [navigation](navigation.md) ([M5](../roadmap.md)). Checked as listed there.

- 2026-12-08: In graphs with a timeline the ruler stays above the panel, which starts 32 px below it; the dive rescales its date marks. Checked in screenshots mid-dive and open, and e2e.
- 2026-12-08: Built ([M4](../roadmap.md)). Checked: unit and e2e (36/36 on the release build; the overlay and drag scenarios again with `--repeat-each 2`, 40/40); screenshots of `_feature-test` with time slowed 25× (the `requestAnimationFrame` timestamps divided by 25, so the transition lasts about 11 s), taken every half second, which showed the panel appearing in the node's color over the node, growing while the map zooms behind it, turning to paper, and the content fading in last; a short panel. **Not confirmed by hand:** the feel at real speed on a real GPU; the e2e runs use software rendering, where frames are slow. The 60 fps check for `_stress` doesn't apply, since `renderer` and `layout` weren't touched; the overlay test on `_stress` passes.

## Gotchas

- Rust drives the animation frame by frame, so the camera and the panel always agree. Animate through `dive::pose`, not with a CSS transition: a CSS animation would run on its own clock and drift from the camera.
- `Handle::open` borrows the canvas state, so callers must not hold a borrow. `canvas.rs` releases its own before calling it.
- `dialog.close()` queues a `close` event that arrives after the fact; `closed_by_browser` ignores it if the dialog has already been opened again. (Without that check, opening a node right after closing one sometimes closed it again.)
- Leptos's `ElementExt::style` is in scope in `overlay.rs`, so `element.style()` is ambiguous there; use the `css()` helper.
- The per-frame inline styles (`transform`, `opacity`, `background-color`, `border-radius`) are removed when the transition ends. Don't leave rules for them in `style.css` that assume they are set.
- `RULER_ALPHA` (0.9) in `overlay.rs` must match the ruler's background in `style.css`; the driver sets the ruler's `background-color` inline while the overlay runs and removes it on close.
- The overlay is opened and closed by the router ([navigation](navigation.md)); `Handle::open` and `close` are not called from the UI directly.
- The panel's resting rectangle is measured in window coordinates and converted to canvas coordinates (`Handle::measure`), because the canvas starts where the sidebar ends.
- The arrow buttons and the panel's text fade together through `set_faded` / `clear_faded`; their inline `opacity` is removed like the others when a transition or hop ends.
- Reactive blocks in `Overlay` must be `Send`, so they reach the `Handle` (an `Rc`) through a `StoredValue::new_local`.
