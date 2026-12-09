# navigation

Moving between nodes: arrow clicks, links inside the overlay, wiki links, fly-to requests, and URL hash routing with deep links and the Back button.

## Files

- `crates/app/src/nav.rs` (planned): navigation actions (`open_node`, `frame_edge`, `close`) that update the state and request camera animations.
- `crates/app/src/router.rs` (planned): URL hash ↔ state, and the browser history.

## How it works

**Actions:**

| Trigger | Action |
| --- | --- |
| Arrow click on the canvas (no overlay open) | `frame_edge`: the camera **flies to frame both endpoint nodes** (`Camera::frame`). The edge stays highlighted, with its label pinned. It does not open a node; clicking either node then opens it. |
| Arrow button in the overlay's side margin (built in M5) | Opens the node at the other end of that connection: causes on the left, effects on the right |
| "← Caused by" / "Led to →" item, or a wiki link | Opens that node |
| Index entry in the [sidebar](sidebar.md) | Flies to that node and opens it |

**Opening while the overlay is already open:** the panel content cross-fades while the camera flies to the new node (van Wijk–Nuij fly-to, [renderer](renderer.md)), with a short capped duration of about 400 ms so the two finish together. The margins are plain background, so the flight isn't seen. Closing zooms out from the last node; no pre-open camera view is saved. Clicking a node on the canvas opens its overlay already ([viewer](viewer.md)); the rest of this page is built in M5.

**Initial view:** centered on `root` if `overview.md` sets one; otherwise the whole graph fitted to the view.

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

None of its own. Fly-to timing is in [renderer](renderer.md#config--tunables).

## Tests

- e2e: each row of the actions table; deep links to a graph and to a node; Back and Forward; an unknown node id.
- By hand: you can walk the whole of `_feature-test` without closing the overlay.

## Changes

- 2026-12-08: In-overlay navigation decisions from [M5](../todo/navigation-m5-arrows-and-fly-to.md#decisions) added: capped fly-to, and closing returns to the last node.
- 2026-12-08: Planned. Not yet built ([M5](../todo/navigation-m5-arrows-and-fly-to.md); routing in [M6](../todo/sidebar-m6-sidebar-filters-routing.md)).

## Gotchas

- An arrow on the canvas frames both nodes; an arrow button in the overlay's margin navigates. This was a deliberate decision ([decisions](../decisions.md)); don't "fix" it into one behavior.
