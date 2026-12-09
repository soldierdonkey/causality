# layout-m3-timeline-and-drag

Replace the temporary placement with the real layout: timeline mapping, grid, auto-placement, physics and dragging. Save positions in localStorage, and let authors write them back into the `.md` files.

- **Feature:** `layout` ([doc](../features/layout.md)); also [persistence](../features/persistence.md), [content-model](../features/content-model.md) (write-back), [cli](../features/cli.md) (`apply-layout`)
- **Added:** 2026-12-08
- **Progress:** 11/11 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:**
  - dragging feels smooth;
  - nothing overlaps at rest;
  - dated nodes never leave their date;
  - a downloaded layout is identical to the original files except for the position lines.

## Decisions

Settled on 2026-12-08. Change them here if the plan changes.

| Topic | Decision |
| --- | --- |
| Automatic time scale | Busiest window relative to the span: slide a window of span/10 over the dated nodes, and pick units per year so the densest window averages at least one footprint width (`NODE_W`) per node. Round **down** to a 1–2–5 step, then clamp the **total width** (about 20–400 node widths, tunable) instead of using per-year limits. Replaces "busiest decade" and `UNITS_PER_YEAR_MIN/MAX` in the [layout doc](../features/layout.md). |
| What counts as changed | `changed_anchors()` and localStorage compare against the **load-time** anchors (authored or auto-placed): only dragged and displaced nodes are stored. **Download layout** compares each node's current anchor against its **file**, so the zip "freezes" the layout: dragged, displaced, auto-placed and settle-moved nodes all get a `position:` line. Update [persistence](../features/persistence.md) and [data-map](../data-map.md#layout-download) to say so. |
| Undated `x` in timeline mode | Stays in cells, as in [data-map](../data-map.md#positions-and-the-grid). It can drift relative to dated nodes when the scale steps; the settle pass prevents overlaps and the author re-drags. Add this to the [layout doc](../features/layout.md)'s Gotchas. |
| Collision footprint | Nodes collide on their 4×2-cell footprint (160×56) with no extra gap, so footprints on rows 4 and 6 rest cleanly. The gap is drawn inside it: the renderer insets the visible box by 4 on each side (152×48). `COLLISION_GAP` becomes a `NODE_INSET` tunable. |
| Drop rule | The dropped node wins: its anchor snaps to the nearest cell where it was released, even if occupied. Any neighbour whose anchor now overlaps it moves to its nearest free cell (breadth-first search) and glides there; the rest spring back. Fixes "nearest free cell" in the [layout doc](../features/layout.md). |
| Whiskers in collisions (R1) | Box only; whiskers may cross. Settles Open Question R1 in [decisions](../decisions.md). |
| Overlapping authored positions | The settle pass takes nodes in date order, then file order; the later one moves to its nearest free cell. `cg check` also warns, for example "`a` and `b` overlap on row 4; `b` will be moved." The cli runs `cg-layout`'s placement for this. |
| First frame | Already at rest: `LayoutState::new` resolves anchors synchronously (placement + settle), sets positions = anchors, and starts asleep. Nothing glides on load. |
| Layout buttons before M6 | A small fixed toolbar, top-right, with Reset layout and Download layout. Shown only while the graph's `cg:layout:<graph-id>` key exists. M6 may move it into the sidebar. |
| Zip writer | The `zip` crate with only its pure-Rust deflate feature (miniz_oxide), built for `wasm32`. |
| Write-back locating | A line scanner in `writeback.rs`: a top-level `position:` key at column 0 plus its indented continuation lines, spliced out and replaced. It does not use the YAML parser, so the YAML crate stays out of this path. |
| Click vs. drag | A press on a node becomes a drag after 4 screen pixels of movement (`DRAG_THRESHOLD_PX`); less is a click. |

## Steps

- [x] Timeline mapping: linear automatic scale (busiest span/10 window, 1–2–5 quantized, total-width clamp; see Decisions), midpoint for ranges, `whiskers()`
- [x] Grid: cell conversion, nearest free cell (breadth-first search)
- [x] Auto-placement (dated, undated-in-timeline, free mode) and the settle pass (later node yields); `cg check` overlap warning through `cg-layout`
- [x] Simulation: anchor spring, footprint collision (box only, vertical only for dated nodes), damping, fixed step, sleep; renderer draws the box inset by `NODE_INSET`
- [x] Drag: pin, x locked for dated nodes, release rules (dropped node snaps to the nearest cell even if occupied, others spring back, overlapped neighbours reassigned to the nearest free cell), `changed_anchors()`
- [x] Wire into the app: click vs. drag threshold (4 px); redraw while awake; first frame already at rest
- [x] Layout tests (the list in the [layout doc](../features/layout.md#tests))
- [x] localStorage save and load, and Reset layout (top-right toolbar, shown only while the key exists)
- [x] `content-model` write-back (line scanner) plus byte-for-byte round-trip tests
- [x] Download layout (`zip` crate + upload-instructions dialog; every node whose anchor differs from its file, see Decisions) and `cg apply-layout`
- [x] e2e: drag, reload, persists, reset; zip contents (dragged + auto-placed files, each differing only in its position line). Check `_stress` at 60 fps while dragging. Update docs and CHANGELOG.

## Files

- `crates/layout/src/*.rs`
- `crates/content-model/src/writeback.rs`
- `crates/cli/src/apply_layout.rs`, `crates/cli/src/check.rs`, `crates/cli/Cargo.toml` (overlap warning)
- `crates/renderer/` (node inset)
- `crates/app/src/persistence.rs`, `crates/app/src/canvas.rs`, `crates/app/Cargo.toml` (`zip`), `crates/app/style.css` (toolbar)

## Notes

- 2026-12-08: Automatic time scale: considered a span/10 window with 1–2–5 quantization, the literal busiest decade, uniform span ÷ count (the M2 rule), and a median-gap rule. Chose the span-relative window, because a fixed decade breaks for graphs that span weeks or millennia, and quantization keeps the scale (and authored positions) stable when nodes are added.
- 2026-12-08: What counts as changed: considered moved-only everywhere (the old spec), moved-only in localStorage with a zip that freezes every auto-placed and settle-moved node, and the same behind an opt-out checkbox. Chose the freezing zip, because only it makes the published graph match what the author arranged, and it repairs overlapping authored positions in the files.
- 2026-12-08: Undated `x` in timeline mode: considered keeping cells and accepting drift, a computed x with vertical-only drag (a format-meaning change), and freezing the scale with a new `timeline_scale:` field. Kept cells, because undated nodes are rare in dated graphs, quantization makes scale steps uncommon, and the fix is one drag.
- 2026-12-08: Download layout must reproduce files byte for byte, but the bundle's `body_md` is trimmed and has rewritten image paths. So the bundle now also keeps `source_head` and `source_tail` (bundle version 2).
- 2026-12-08: Collisions act only while a node is held. With them on after a release, a node can wedge against a neighbour on the way to its anchor and rest overlapping ([layout](../features/layout.md#how-it-works)).
- 2026-12-08: All steps done. Left open for one "done when" that only a person can judge: **dragging feels smooth**. Try it in `trunk serve` on `#/_feature-test`, `#/_feature-test-undated` and `#/_stress`; then close this todo ([workflow](README.md#finishing-a-todo)).
