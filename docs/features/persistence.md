# persistence

Keeps dragged positions. Readers' changes are saved in their browser's localStorage. Authors use **Download layout** to get the changed `.md` files with new `position:` lines, ready to upload to GitHub. A reader's tinkering never changes the published graph.

## Files

- `crates/app/src/persistence.rs`: `load`, `save`, `clear` (localStorage), `encode` (the saved-layout JSON) and the `Toolbar` component. Download layout and its upload-instructions dialog are planned.
- `crates/content-model/src/saved.rs`: `SavedLayout`, `SavedPosition`, `SAVED_LAYOUT_VERSION`: the JSON shared with `cg apply-layout`.
- `crates/app/src/canvas.rs`: saves after each drop, restores on load, and `reset_layout`.
- `crates/app/style.css`: `.layout-toolbar`.
- `e2e/tests/persistence.spec.ts`: the e2e scenarios.

## How it works

- **Save:** after each `drag_end`, the app writes `LayoutState::changed_anchors()` into the localStorage key `cg:layout:<graph-id>` (format in [data-map](../data-map.md#saved-layout-localstorage)). `changed_anchors()` compares with the anchors the graph **opened** with (authored or auto-placed), so only dragged and displaced nodes are stored.
- **Load:** after the bundle loads, saved anchors override the authored ones (`LayoutState::restore`), before the first frame, so nothing glides. Saved nodes take precedence: any other node one now overlaps (the content may have changed) moves to a free cell. Entries for ids that no longer exist, unreadable values and other versions are ignored.
- **Buttons:** a small toolbar at the top right, below the ruler, shown only while the graph's key exists. M6 may move it into the sidebar.
- **Reset layout:** deletes the key, and the nodes glide back to the anchors the graph opened with (`LayoutState::reset`).
- **Download layout:**
  1. For each changed node, apply [content-model write-back](content-model.md#how-it-works) to its `front_matter_raw` from the bundle, and rejoin it with the body.
  2. Zip the changed files under `nodes/`, plus `layout.json` (format in [data-map](../data-map.md#layout-download)).
  3. Offer it as `<graph-id>-layout.zip`.
  4. A small dialog explains the upload: on GitHub, open the graph's `nodes/` folder → "Add file" → "Upload files" → drop the files → commit.
- Authors who work with a local copy run `cg apply-layout layout.json content/<graph-id>` instead ([cli](cli.md)).

## Config / tunables

None.

## Tests

- Unit (`persistence.rs`, `saved.rs`): the JSON shape, ids round-tripping, stale and broken values ignored. Unit (layout): `restore` and `reset`.
- e2e (`tests/persistence.spec.ts`): drag, reload, and the position persists; only moved nodes are stored; Reset restores the opened layout and hides the toolbar; a dated node is stored as `{ y }` with its displaced neighbour.
- The byte-for-byte guarantee itself is unit-tested in [content-model](content-model.md#tests).

## Changes

- 2026-12-08: Dragged positions are saved per graph in localStorage and restored on load; Reset layout ([M3](../todo/layout-m3-timeline-and-drag.md)).
- 2026-12-08: Planned. Not yet built ([M3](../todo/layout-m3-timeline-and-drag.md)).

## Gotchas

- The bundle must contain `source_path`, `source_head`, `front_matter_raw` and `source_tail` for each node, or write-back can't work. `body_md` can't replace `source_tail`: it is trimmed, and its image paths are rewritten.
- If an author edits a file on GitHub after a reader saved a layout, the reader's saved anchors still apply. Reset layout clears them.
- Browsers may refuse storage (some private windows, blocked cookies). Dragging still works; the layout is just not kept, and a warning goes to the console.
- localStorage is per site, not per folder: two deployments on one domain with the same graph id share a saved layout.
