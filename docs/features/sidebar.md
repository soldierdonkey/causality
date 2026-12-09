# sidebar

The overview panel on the left. It shows the graph's thesis and essay from `overview.md`, a legend, the [filters](filters.md), and a collapsible index of every node. It always shows the overview, whichever node is open. The canvas sits beside it and shrinks to make room.

## Files

- `crates/app/src/sidebar.rs`: the `Sidebar` component, `SidebarData` and `data()` (what it shows, built from the `Graph`), the `Actions` it asks of the canvas, the legend, the filter controls and the index's keyboard handling, and the collapse state in localStorage (`load_open`).
- `crates/app/src/node_index.rs`: `Entry`, `entries()` (the index's order) and `matches_search`. Pure, so it tests natively.
- `crates/app/src/main.rs`: lays out `.app` (sidebar and `.canvas-area`), builds `SidebarData` once the graph has loaded, and owns the `open` and `filter` signals.
- `crates/app/src/canvas.rs`: `highlight` (an index entry's focus lights its node and pans it into view), the camera shift when the canvas is resized by the sidebar, `CanvasState::origin`.
- `crates/app/src/nav.rs`: `reveal_camera` and `reveal_inset` (the pan for a node that is off-screen).
- `crates/app/style.css`: `.app`, `--canvas-left`, `--sidebar-width`, `.canvas-area`, `.sidebar*`, `.legend*`, `.filter*`, `.range*`, `.index*`.
- `crates/app/Cargo.toml`: web-sys features `ResizeObserver`, `HtmlInputElement`.
- `e2e/tests/sidebar.spec.ts`, `e2e/tests/index.spec.ts`: the e2e scenarios ([testing](testing.md)).

## How it works

**Layout.** `.app` holds the sidebar and `.canvas-area`, a fixed box that starts at `--canvas-left`: `--sidebar-width` (340 px) while the sidebar is open, 0 while it is collapsed (`data-sidebar` on `.app`). The canvas, the time ruler, the layout buttons, the tooltips, the pinned arrow's label and the notice are all positioned inside `.canvas-area`, so the pointer coordinates the canvas reports (relative to itself) line up with them. The [overlay](viewer.md) is a modal `<dialog>` positioned over the canvas area, so the sidebar stays visible beside it (inert, while the overlay is open). Its side margin applies on the sidebar's side too, so the graph stays visible between them.

**Collapse.** The ‹ button in the header collapses the sidebar to a thin tab (`.sidebar-tab`, "Overview ›") at the canvas's left edge, which floats over the canvas and expands it again. The choice is remembered in localStorage under `cg.sidebar.open` (`"true"` or `"false"`); the sidebar is open until the reader collapses it. Focus moves to the control that replaces the one that was used. Collapsing resizes the canvas. A `ResizeObserver` on it (the same handler as the window's `resize`) notices that the canvas's left edge moved by Δ and moves the camera's center by Δ / (2 · scale) in x, so every node stays where it was in the window. It does not animate.

From top to bottom:

1. **Title and thesis:** `title` (the page's `h1`), a "All graphs" link to `#/` when the landing page lists more than one graph, and `thesis` from `overview.md`, set off by a rule on its left as the graph's argument. The thesis is a paragraph long, in italics. It is rendered as inline Markdown (`markdown::render_inline`, no `<p>`), so `*emphasis*`, bold, web links and wiki links work; emphasis is set upright (`.sidebar-thesis em`), the reverse of the italic around it. Wiki links in it open the node with the essay's click handler.
2. **Essay** (a `<details>`, open): the body of `overview.md`, rendered by [viewer](viewer.md)'s `markdown.rs`. Wiki links open the node (a delegated click handler, as in the overlay).
3. **Legend:** each category as a swatch button, `Uncategorized` if some node has no category, and the styles of a major node, a minor node and the root. A category button toggles it in the [filters](filters.md) (`aria-pressed`, struck through while off).
4. **Time scale** (dated graphs only): a slider from 100% down to `TIME_SCALE_MIN` (3%) that compacts the timeline's horizontal scale, so far more of the graph fits on screen at once (`canvas::set_time_scale`: the graph is laid out again with `LayoutState::with_time_scale`, the saved positions are restored, and the camera keeps looking at the same date at the same zoom). Command-scroll over the canvas moves the same slider continuously (the date under the pointer stays put; `CanvasState::apply_time_scale`). A "Full width" button, shown while it is compacted, puts it back. The scale isn't remembered between visits. **Download layout** refuses while it is compacted, since the positions wouldn't fit the published graph ([persistence](persistence.md)).
5. **Filters** (a `<details>`, open): see [filters](filters.md).
6. **Index** (a `<details>`, open): every node, with a search box.

**Index.** It is the **accessible version of the graph**: real buttons, in an order that reads like the graph.
- *Order* (`node_index::entries`): in a dated graph, dated nodes by date (a range sorts by its start), then undated nodes alphabetically; nodes on the same date by title. In free mode, alphabetical. Alphabetical ignores case.
- *Entry:* a dot in the node's color, the title, the date. The accessible name is the title, date and category. Entries of nodes a filter greys are dimmed (`.greyed`) and still work.
- *Search:* a box above the list hides the entries whose titles don't contain the text (ignoring case); a status line says how many are left. Esc in the box clears it; ArrowDown moves into the list.
- *Keyboard:* the list is one tab stop (roving `tabindex`: the entry that last had focus, else the first visible one). ArrowUp, ArrowDown, Home and End move between visible entries. Enter or a click opens the node.
- *Focus highlights the node:* focusing an entry lights its node on the canvas like a hover (`canvas::highlight`), and blur lets go. If the focus came from the keyboard (`:focus-visible`) and the node is not fully inside the canvas (inset `REVEAL_MARGIN_PX` at each edge, and below the ruler in a dated graph), the camera pans the shortest way that brings it in (`nav::reveal_camera`, `PAN_MS`), without changing zoom; an on-screen node doesn't move the view. A click doesn't pan, since it is about to open the node.
- *Opening:* Enter or a click goes through [navigation](navigation.md) (`nav::open_node`): the URL becomes `#/<graph>/<node>` and the overlay dives to the node.
- *Focus return:* when the overlay closes, focus goes back to the index entry of the node the reader ended on, if the overlay was opened from the index. If it was opened any other way (a canvas click, a wiki link), focus goes to the canvas area (`.canvas-area`, which has `tabindex="-1"`).

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `--sidebar-width` | `style.css` | 340px | Panel width, and where the canvas starts while it is open |
| `OPEN_KEY` | `sidebar.rs` | `cg.sidebar.open` | The localStorage key that remembers the collapse |
| `REVEAL_MARGIN_PX` / `RULER_HEIGHT_PX` | `nav.rs` | 24 / 28 | How close to the canvas's edges a node counts as in view, and the room for the ruler |
| `PAN_MS` | `canvas.rs` | 250 | How long the pan to a focused node takes |

## Tests

- Unit: `node_index.rs` (dated order, ties, undated last, alphabetical in free mode, search); `sidebar.rs` (`data()`); `nav.rs` (`reveal_camera`: in view, off-screen, cut by an edge, too big, the ruler's room).
- e2e (`sidebar.spec.ts`): Command-scroll moves the slider; the time scale (positions scale, no overlaps, the camera keeps its date, a node still opens, Full width restores; none in a free graph); title, thesis (its emphasis is an upright `<em>`), essay and its image; the canvas fills the area beside the sidebar; a wiki link in the essay opens the node, with the overlay over the canvas area; collapse keeps nodes where they are, and is remembered across a reload; a click on a node works beside the sidebar; no date range in a free graph; the published `assignment` graph has the target shape.
- e2e (`index.spec.ts`): order in a dated and a free graph; search; one tab stop, arrow keys, Home and End, every node reachable from the keyboard; hidden entries are skipped; focus lights the node, an off-screen node is panned in without a change of zoom and an on-screen one doesn't move the view; Enter opens the node and Esc returns focus to the entry; focus return after a click and after a hop; the canvas area gets focus after a canvas click; dimmed entries of greyed nodes.
- By hand: see Changes.

## Changes

- 2026-12-09: The thesis is rendered as inline Markdown, so authors can italicize a title or a term in it. Checked: unit (`data()` gives `<em>` and a wiki link with no `<p>`); e2e (`sidebar.spec.ts`).
- 2026-12-09: Command-scroll compresses the timeline (and stretches it back) around the pointer, sharing the slider's state. It replaces the earlier note that it was a zoom alias.
- 2026-12-09: Time-scale slider added: with real history most events fall in a few years, so at full width only a couple of nodes fit on screen together. Checked: unit and e2e; a screenshot of `assignment` at 6%, where the whole graph is in view at the minimum zoom.
- 2026-12-08: Built ([M6](../roadmap.md)): the panel with thesis, essay, legend, filters and index, collapse with the camera shift, keyboard index, focus highlight and pan, focus return. Checked: unit tests; e2e (the whole suite, release build); screenshots of `_feature-test` and `assignment` with the sidebar open, with a node open beside it, and with the filters set. **Not confirmed by hand:** the feel of the pan at real speed on a real GPU, and with a screen reader (M7).

## Gotchas

- Everything positioned over the canvas belongs in `.canvas-area`, with `position: absolute`. A `position: fixed` element there would ignore the sidebar's width, and the canvas-relative pointer coordinates would be off by it.
- The overlay's panel rectangle is measured in window coordinates and converted to the canvas's (`Handle::measure` subtracts `CanvasState::origin`), because the dive moves the panel from the node's box, which is in canvas coordinates.
- The sidebar's data is built once, when the graph loads. `main.rs` waits a tick before starting the canvas so the page has laid the sidebar out first; otherwise the first view would be centered for the wrong width.
- A wiki link in the thesis or the essay has `href="#"` only as a placeholder; the click handler cancels it and navigates.
- Opening a native `<dialog>` modally makes the rest of the page inert, so a click on the sidebar while the overlay is open lands on the dialog's backdrop and closes it.
