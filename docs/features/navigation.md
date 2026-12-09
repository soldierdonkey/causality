# navigation

Moving between nodes: arrow clicks, links inside the overlay, wiki links, fly-to requests, and URL hash routing with deep links and the Back button.

## Files

- `crates/app/src/nav.rs`: the navigation actions `open_node`, `open_node_by_id`, `frame_edge` and `close`, and `FRAME_PADDING_PX`. Every navigation goes through them, so the router can hook in at one place.
- `crates/app/src/router.rs` (planned, [M6](../todo/sidebar-m6-sidebar-filters-routing.md)): URL hash ↔ state, and the browser history.
- `crates/app/src/canvas.rs`: the arrow click (`Pan::edge`, `Click`), the pinned arrow (`pin_edge`, `refocus`), the fly-to driver (`fly_to`, `cancel_fly`, `CanvasState::step_fly`) and `initial_camera`.
- `crates/app/src/overlay.rs`: the hop (`Handle::hop`, `advance_hop`), the arrow buttons (`arrows_view`, `arrow_button`), the footer buttons and the wiki-link click (`Handle::click`).
- `crates/app/src/tooltip.rs`: `PinnedLabel`, the pinned arrow's label.
- `crates/app/src/markdown.rs`, `crates/app/src/panel.rs`: wiki links as `a.wiki-link`; `Connection::node`.
- `crates/app/style.css`: `.overlay-arrows`, `.overlay-arrow*`, `.overlay-connection-link`, `.wiki-link`, `.edge-label`.
- `crates/renderer/src/camera.rs`: `Camera::frame` and `Flight` ([renderer](renderer.md)).
- `e2e/tests/navigation.spec.ts`: the e2e scenarios.

## How it works

**Actions:**

| Trigger | Action |
| --- | --- |
| Arrow click on the canvas (no overlay open) | `frame_edge`: the camera **flies to frame both endpoint nodes** (`Camera::frame`). The edge stays highlighted, with its label pinned. It does not open a node; clicking either node then opens it. |
| Arrow button in the overlay's side margin | `open_node` on the node at the other end of that connection: causes on the left, effects on the right |
| "← Caused by" / "Led to →" item, or a wiki link | `open_node` on that node |
| Index entry in the [sidebar](sidebar.md) | Flies to that node and opens it |

**`frame_edge`** (a click on an arrow of the canvas). A press on an arrow that moves less than `DRAG_THRESHOLD_PX` is a click; a longer one pans, as on empty space. The click:
1. pins the arrow (`CanvasState::pinned`): it stays `Hovered` and its two ends `Lit` while the rest is dimmed, even when the pointer is elsewhere. Hovering something else lights that instead, and the pin shows again when the hover ends;
2. shows its label (the edge's label, else "Cause → Effect") in a DOM label (`.edge-label`) centered above the arrow's midpoint. Each frame moves it with the camera. The hover tooltip isn't shown on the pinned arrow;
3. flies the camera to `Camera::frame` of the two nodes with `FRAME_PADDING_PX` (96) around them. It never opens a node.

The pin is cleared by a click on empty canvas, a click on another arrow (which replaces it), or opening a node. A pan, a wheel zoom or a new press takes the camera over from a flight in progress.

**`open_node` with the overlay closed:** the dive described in [viewer](viewer.md). The overlay ignores it while it is opening or closing.

**`open_node` with the overlay already open (a "hop"):**
- the panel's content and the arrow buttons fade out, the panel's data is swapped at the faintest point and scrolled to the top, and focus goes to the panel (the control that was used is gone), then everything fades in (`dive::hop_opacity`);
- meanwhile the camera flies to the new node at the dive's scale ([renderer](renderer.md#how-it-works)), capped at `OVERLAY_FLY_MS` (400 ms), so both finish together. The margins are plain background, so the flight itself isn't seen; its visible effect is the time ruler in a dated graph, which keeps following the camera;
- another hop while one runs retargets it: in the first half only the destination changes; in the second half the new content fades back out from where it is. Esc halfway swaps in the destination's data and closes from it. A hop to the node already shown does nothing;
- with reduced motion the camera jumps and the content fades over 150 ms.

**Closing.** Closing zooms out from the node the reader ended on. If the reader never left the node they opened, it ends on exactly the camera they had before opening (the [M4](viewer.md) behavior). After a hop it ends centered on the last node, at the scale the reader had when they opened the overlay. (The M5 decision was "closing returns to the last node, with no saved pre-open camera view". The saved camera is kept only so that an unnavigated close stays exact, as in M4, and the scale has to come from somewhere. A deep link has none, so M6 will pick a scale for it.)

**Wiki links** are `<a class="wiki-link" href="#" data-node="id">` for a node that exists (`markdown.rs`); a delegated click handler on the dialog opens the node and cancels the `#`. Inside another link, or to an unknown id, a wiki link is its text. They stay links in sources and the footer. They don't touch the URL until the router exists.

**Initial view:** with a `root` in `overview.md`, centered on it at the scale that would fit the whole graph, kept between `INITIAL_SCALE_MIN` (0.5, so titles stay readable) and `INITIAL_SCALE_MAX` (1). Without one, the whole graph fitted to the view, or, if that is too small to read, `INITIAL_SCALE_MIN` on the graph's middle (`initial_camera`).

**Routing:**

| Hash | Shows |
| --- | --- |
| `#/` | Landing page ([app-shell](app-shell.md)) |
| `#/<graph-id>` | The graph, with no overlay open |
| `#/<graph-id>/<node-id>` | The graph, with that node's overlay open |

- Each navigation pushes a history entry, so Back closes the overlay or returns to the previous node.
- An unknown node id opens the graph and shows a small "node not found" notice.
- Filter state is not part of the URL yet ([roadmap](../roadmap.md#later)).

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `FRAME_PADDING_PX` | `nav.rs` | 96 | Space around the two nodes when an arrow is framed |
| `INITIAL_SCALE_MIN` / `INITIAL_SCALE_MAX` | `canvas.rs` | 0.5 / 1.0 | The scale range of the first view when there is a root |

Fly-to timing (`FLY_MS`, `OVERLAY_FLY_MS`) and `FRAME_SCALE_MAX` are in [renderer](renderer.md#config--tunables).

## Tests

- Unit: `Camera::frame` and `Flight` ([renderer](renderer.md#tests)); `hop_opacity` (`dive.rs`); `initial_camera` (`canvas.rs`); wiki links and `Connection::node` (`markdown.rs`, `panel.rs`).
- e2e (`navigation.spec.ts`):
  - arrow click on the canvas: both nodes framed, the arrow pinned and lit with its label at its midpoint, a click on empty canvas or a node lets go; a drag from an arrow pans instead;
  - the first view on the root;
  - arrow buttons: sides, positions, tooltip on hover and on focus, opening the node at the other end, with the camera centering it at the same scale, Enter on a focused button;
  - footer items and wiki links (with their own text and bare), unchanged URL;
  - a walk across `_feature-test` without closing the overlay (arrow buttons and wiki links, to the BCE nodes and the undated node);
  - the cross-fade and the flight overlapping, with the arrows fading with the content;
  - closing after navigating, and Esc mid-hop; margin click between buttons; Tab order; reduced motion; a column taller than the panel scrolls; a node with many connections in `_stress`.
- Not yet: the sidebar index entry row; deep links, Back and Forward, an unknown node id (M6).
- By hand: see Changes.

## Changes

- 2026-12-08: Built ([M5](../roadmap.md)): arrow clicks, arrow buttons, footer items and wiki links, the hop, fly-to, the first view on the root. Checked: unit tests; e2e (the whole suite, release build); screenshots of a pinned arrow and of the overlay with its margin buttons and a tooltip. **Not confirmed by hand:** the feel of the fly-to and the hop at real speed on a real GPU (the e2e runs use software rendering). Routing and the sidebar index entry are still M6. `_stress` 60 fps check: a fly-to ran at 61 fps with `render` at 0.4–0.6 ms ([renderer](renderer.md#changes)).
- 2026-12-08: In-overlay navigation decisions from [M5](../roadmap.md) added: capped fly-to, and closing returns to the last node.

## Gotchas

- An arrow on the canvas frames both nodes; an arrow button in the overlay's margin navigates. This was a deliberate decision ([decisions](../decisions.md)); don't "fix" it into one behavior.
- `open_node` takes the canvas state's overlay handle and the overlay borrows the canvas state again, so call the `nav` functions only when no borrow of the state is held (`canvas.rs` releases its own first).
- A flight sets the camera from `CanvasState::draw`, so anything else that sets the camera (the overlay's dive, a pan) must call `cancel_fly` first, or the flight overrides it on the next frame. `set_modal(true)`, `Handle::close` and the pointer handlers already do.
- Wiki links have `href="#"` only as a placeholder; the click handler cancels it. The router in M6 should give them real `#/graph/node` hrefs.
