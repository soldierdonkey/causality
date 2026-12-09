# persistence

Keeps dragged positions. Readers' changes are saved in their browser's localStorage. Authors use **Download layout** to get the changed `.md` files with new `position:` lines, ready to upload to GitHub. A reader's tinkering never changes the published graph.

## Files

- `crates/app/src/persistence.rs`: `load`, `save`, `clear` (localStorage), `encode` (the saved-layout JSON), `download` (the zip) and the `Toolbar` and `UploadDialog` components.
- `crates/app/Cargo.toml`: `zip` with only its pure-Rust deflate backend (`flate2` with `miniz_oxide`).
- `crates/content-model/src/saved.rs`: `SavedLayout`, `SavedPosition`, `SAVED_LAYOUT_VERSION`: the JSON shared with `cg apply-layout`.
- `crates/app/src/canvas.rs`: saves after each drop, restores on load, `reset_layout` and `download_layout`.
- `crates/app/style.css`: `.layout-toolbar`, `.upload-dialog`.
- `e2e/tests/persistence.spec.ts`: the e2e scenarios.
- `e2e/tests/zip.ts`: a small zip reader for them.

## How it works

- **Save:** after each `drag_end`, the app writes `LayoutState::changed_anchors()` into the localStorage key `cg:layout:<graph-id>` (format in [data-map](../data-map.md#saved-layout-localstorage)). `changed_anchors()` compares with the anchors the graph **opened** with (authored or auto-placed), so only dragged and displaced nodes are stored.
- **Load:** after the bundle loads, saved anchors override the authored ones (`LayoutState::restore`), before the first frame, so nothing glides. Saved nodes take precedence: any other node one now overlaps (the content may have changed) moves to a free cell. Entries for ids that no longer exist, unreadable values and other versions are ignored.
- **Buttons:** a small toolbar at the top right, below the ruler, shown only while the graph's key exists. M6 may move it into the sidebar.
- **Reset layout:** deletes the key, and the nodes glide back to the anchors the graph opened with (`LayoutState::reset`).
- **Download layout:** compares each node's current anchor with what its **file** says (`LayoutState::file_changes`), not with the anchors the graph opened with. So the zip **freezes** the layout: dragged, displaced, auto-placed and settle-moved nodes all get a `position:` line, and the published graph matches what the author arranged.
  1. For each such node, apply [content-model write-back](content-model.md#how-it-works) to the original file (`Node::source_text()` from the bundle).
  2. Zip those files under their `nodes/` paths, plus `layout.json` listing the same nodes (format in [data-map](../data-map.md#layout-download)).
  3. Offer it as `<graph-id>-layout.zip`.
  4. A dialog explains the upload: on GitHub, open the graph's `nodes/` folder → "Add file" → "Upload files" → drop the files → commit. It also names the `cg apply-layout` command.

  If every file already says the layout, nothing is downloaded and the dialog says so.
- Authors who work with a local copy run `cg apply-layout layout.json content/<graph-id>` instead ([cli](cli.md)).

## Config / tunables

None.

## Tests

- Unit (`persistence.rs`, `saved.rs`): the JSON shape, ids round-tripping, stale and broken values ignored, the zip's contents (byte-order mark, CRLF, subfolders, non-ASCII names). Unit (layout): `restore`, `reset`, `file_changes`; property tests check that writing the changes into the files reopens as exactly the same layout.
- e2e (`tests/persistence.spec.ts`): drag, reload, and the position persists; only moved nodes are stored; Reset restores the opened layout and hides the toolbar; a dated node is stored as `{ y }` with its displaced neighbour; in both modes, the downloaded zip holds exactly the files whose place differs (the dragged and the auto-placed ones), each differing from `content/` only in its position line, and the dialog opens and closes.
- The byte-for-byte guarantee itself is unit-tested in [content-model](content-model.md#tests).

## Changes

- 2026-12-09: **Download layout** shows a message instead of a zip while the timeline is compacted (the sidebar's time scale, [sidebar](sidebar.md)): the positions would be those of the compacted layout.
- 2026-12-08: Download layout and the upload dialog. Checked with a screenshot of the dialog ([M3](../roadmap.md)).
- 2026-12-08: Dragged positions are saved per graph in localStorage and restored on load; Reset layout ([M3](../roadmap.md)).
- 2026-12-08: Planned. Not yet built ([M3](../roadmap.md)).

## Gotchas

- The bundle must contain `source_path`, `source_head`, `front_matter_raw` and `source_tail` for each node, or write-back can't work. `body_md` can't replace `source_tail`: it is trimmed, and its image paths are rewritten.
- If an author edits a file on GitHub after a reader saved a layout, the reader's saved anchors still apply. Reset layout clears them.
- Browsers may refuse storage (some private windows, blocked cookies). Dragging still works; the layout is just not kept, and a warning goes to the console.
- The download is usually larger than the drag: the first one lists every node that had no `position`. That is intended.
- localStorage is per site, not per folder: two deployments on one domain with the same graph id share a saved layout.
