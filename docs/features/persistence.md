# persistence

Keeps dragged positions. Readers' changes are saved in their browser's localStorage. Authors use **Download layout** to get the changed `.md` files with new `position:` lines, ready to upload to GitHub. A reader's tinkering never changes the published graph.

## Files

- `crates/app/src/persistence.rs` (planned): reads and writes localStorage, the Reset layout and Download layout buttons, the upload-instructions dialog.

## How it works

- **Save:** after each `drag_end`, the app writes `LayoutState::changed_anchors()` into the localStorage key `cg:layout:<graph-id>` (format in [data-map](../data-map.md#saved-layout-localstorage)).
- **Load:** after the bundle loads, saved anchors override the authored ones. Entries for ids that no longer exist are ignored.
- **Reset layout:** deletes the key, and the nodes glide back to their authored anchors.
- **Download layout:**
  1. For each changed node, apply [content-model write-back](content-model.md#how-it-works) to its `front_matter_raw` from the bundle, and rejoin it with the body.
  2. Zip the changed files under `nodes/`, plus `layout.json` (format in [data-map](../data-map.md#layout-download)).
  3. Offer it as `<graph-id>-layout.zip`.
  4. A small dialog explains the upload: on GitHub, open the graph's `nodes/` folder → "Add file" → "Upload files" → drop the files → commit.
- Authors who work with a local copy run `cg apply-layout layout.json content/<graph-id>` instead ([cli](cli.md)).

## Config / tunables

None.

## Tests

- e2e: drag, reload, and the position persists; Reset restores it; the downloaded zip contains only the changed files, each identical except for the position line.
- The byte-for-byte guarantee itself is unit-tested in [content-model](content-model.md#tests).

## Changes

- 2026-12-08: Planned. Not yet built ([M3](../todo/layout-m3-timeline-and-drag.md)).

## Gotchas

- The bundle must contain `front_matter_raw` and `source_path` for each node, or write-back can't work.
- If an author edits a file on GitHub after a reader saved a layout, the reader's saved anchors still apply. Reset layout clears them.
