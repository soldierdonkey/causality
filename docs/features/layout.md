# layout

The `cg-layout` crate. It turns a `Graph` into node positions and keeps them moving. It handles timeline mapping, the invisible grid, auto-placement, physics, and the drag rules. It does no rendering and has no web dependencies.

## Files

- `crates/layout/Cargo.toml`: depends only on `cg-content-model`.
- `crates/layout/src/lib.rs`: the grid sizes `CELL_W`, `CELL_H`, `NODE_W`, `NODE_H`; the tunables; `authored_overlaps`; `LayoutState` with `new`, `with_time_scale`, `time_scale`, `positions`, `whiskers` and `timeline`.
- `crates/layout/src/timeline.rs`: `Timeline` (date ↔ x), `Whisker`, and the automatic scale (`timeline_for`).
- `crates/layout/src/grid.rs`: `col_of`, `row_of`, `x_of_col`, `y_of_row`, `overlaps`; `nearest_free`.
- `crates/layout/src/place.rs`: `place` (authored positions, auto-placement and edge depth), `settle`, `Overlap`.
- `crates/layout/src/sim.rs`: `step`, `is_asleep`; anchor springs, footprint collisions, damping, fixed timestep, sleep.
- `crates/layout/src/drag.rs`: `drag_start`, `drag_move`, `drag_end`, `held`, the release rules, `changed_anchors`, `file_changes`, `restore` and `reset`.
- `crates/layout/tests/properties.rs`: property tests on random graphs.

## How it works

**Modes.** In timeline mode (`Graph.timeline == true`), x means time. In free mode, both axes are free.

**Timeline mapping.**
- The scale is **linear**: a fixed number of world units per year.
- It is chosen automatically from the busiest stretch. A window of span/10 (`WINDOW_FRACTION`) slides over the nodes' date midpoints, where the span runs from the first day of the earliest date to the last day of the latest. The wanted scale gives the densest window one node width (`NODE_W`) per node.
- That scale is rounded **down** to a 1, 2 or 5 × a power of ten of units per year, so adding a node rarely changes it.
- Then the width of the whole span is kept between `TOTAL_WIDTH_MIN` (20) and `TOTAL_WIDTH_MAX` (400) node widths. A clamped scale needn't be a 1–2–5 step.
- The middle of the span is at x = 0.
- A single-date node is centered on its date. A ranged node is centered on its range's `midpoint()`.
- `whiskers()` returns each ranged node's start and end x, which the [renderer](renderer.md) draws as `|---[node]---|`. Only the box counts for collisions ([decisions](../decisions.md)).

**Grid.** One cell is 40×28 world units, and a node is 160×56 (4×2 cells).
- Anchors snap to cells on both axes in free mode, and on y only in timeline mode, where x stays exactly at the date.
- Authored positions are in cells ([data-map](../data-map.md#positions-and-the-grid)). A position is the **center** of the box.
- Footprints overlap when they are closer than one box on both axes; touching is fine, so boxes on rows 4 and 6 rest cleanly.
- **Nearest free cell:** a breadth-first search outward from the wanted cell (every cell one step away, then two, and so on). Within one ring, the closest in world units wins, then down before up. A dated node's x never changes, so only rows are searched.

**Placement** (`place.rs`) decides every node's anchor. No two anchors overlap.

1. **Fixed nodes** are those whose file gives their whole place: a `position`, with an `x` unless the date gives x. They take it in **date order, then file order** (undated nodes last).
2. **Settle pass:** a later node that would overlap an earlier one yields. After every other fixed node has its place, each yielding node moves to its nearest free cell. `authored_overlaps` reports these pairs, and `cg check` warns about them ([cli](cli.md)).
3. **The rest** are placed one at a time into the nearest free row at their x: first dated nodes in date order, then undated nodes from causes to effects (by edge depth).
   - A dated node, or one with an authored `x`, keeps that x and goes to the nearest free row: the authored `y`, else the row nearest the average y of the connected nodes already placed (row 0 if none).
   - An **undated node in a timeline graph** starts as close as it can to the **middle of the nodes it is connected to** (causes and effects already placed, counted once each): the nearest free cell to their average position, in both axes. With only one side placed, that is right beside it. With none, it is the middle of the graph. If the file gives its `y`, that row is kept and only x is the middle.
   - In free mode, x is edge depth × `DEPTH_SPACING`, so chains run left to right, and the row is chosen as above.

**Edge depth** is the longest chain of causes. Edges that close a cycle are dropped by a depth-first search from nodes with no causes.

**Physics.** Each body has a position, a velocity and an anchor, and one may be held. `step(seconds)` runs fixed steps of `DT` (1/120 s), keeping the remainder for the next call, and simulates at most `MAX_FRAME` (0.1 s) per call, so a hidden tab doesn't cause a burst.
1. An **anchor spring** pulls each body toward its anchor.
2. While a node is held, **footprint collision** pushes apart any two overlapping 160×56 footprints, along the axis where they overlap least, found with a spatial hash. The push is **easy to force through, hard to stay inside** (`push_force` in `sim.rs`): it grows with the overlap up to `PUSH_PEAK_DEPTH` (8 units), so a shallow overlap is shoved out hard and nodes don't linger inside each other. Deeper, it falls to `PUSH_FLOOR` (25%) of that peak, so a node forced further in passes through instead of jamming; once the centers cross, the push reverses and ejects it on the far side. It never falls to nothing, so nothing rests inside another. In timeline mode, dated nodes are pushed **vertically only**. Only boxes collide; whiskers may cross ([decisions](../decisions.md)).
3. **Damping** stops oscillation.
4. The simulation **sleeps** when the total kinetic energy falls below `SLEEP_ENERGY` and, with nothing held, every body is within `SNAP_DISTANCE` of its anchor (it then snaps onto it). `is_asleep()` lets the app stop redrawing.

`LayoutState::new` starts asleep with every body on its anchor, so nothing glides when the graph opens.

**Compacting time.** `LayoutState::with_time_scale(graph, f)` multiplies the automatic scale's units per day by `f` (clamped to 0.01–1; `new` is `f = 1`), so dated nodes sit closer along x and the placement stacks the ones that now collide on more rows. Whiskers and the ruler follow the timeline. The app calls it from the sidebar's time-scale slider ([sidebar](sidebar.md)) and keeps the reader's saved positions with `restore`.

**Collisions act only while a node is held.** Anchors never overlap, so after a release the springs alone reach a clean rest; bodies may pass over each other on the way. With collisions on, a body could wedge against a neighbour on the way to its anchor (dated nodes move only vertically) and rest overlapping.

**Drawn size.** The renderer is given boxes inset by `NODE_INSET` on each side (152×48), so boxes whose footprints touch still show a gap.

**Dragging:**
- `drag_start(node, pointer)` holds the node, keeping the offset between the pointer and its center.
- `drag_move(pointer)` moves it with the pointer. In timeline mode, a dated node's x is locked, so it only moves vertically. Nodes in its path are pushed aside by the collision force.
- `drag_end()`, the **drop rule: the dropped node wins.**
  1. Its anchor snaps to the nearest cell where it was released, even if that cell is occupied.
  2. Every node whose anchor now overlaps it moves to its nearest free cell, taken in date then file order, and glides there.
  3. Every other node keeps its anchor and springs back to it.
- `changed_anchors()` lists the nodes whose anchor differs from the one it had when the graph was opened (authored or auto-placed), for [persistence](persistence.md).

- `file_changes(graph)` lists the nodes whose anchor differs from what their file says, for the layout download.
- `restore(saved)` puts a saved layout back before the first frame, and `reset()` glides back to the anchors the graph opened with ([persistence](persistence.md)).

Readers and authors drag the same way. There is no separate layout mode.

**Eras (later).** An optional `eras` list may later stretch or squeeze chosen periods. It must be additive: graphs without it stay linear ([roadmap](../roadmap.md#later)).

## Config / tunables

These are constants in `crates/layout/src/lib.rs`, chosen during M3. The feel of dragging has been checked only from still frames, so expect to tune the spring, push and damping.

| Key | Default | Effect |
| --- | --- | --- |
| `NODE_W` / `NODE_H` | 160 / 56 | Footprint of a node in world units |
| `CELL_W` / `CELL_H` | 40 / 28 | Grid cell |
| `NODE_INSET` | 4 | How far the drawn box is inset from the footprint |
| `DEPTH_SPACING` | 320 | Horizontal step along a chain of causes in free mode |
| `DT` / `MAX_FRAME` | 1/120 s / 0.1 s | Simulation step, and the most one frame simulates |
| `ANCHOR_K` | 170 | Strength of the spring toward the anchor |
| `PUSH_K` | 7500 | Strength of the push per unit of overlap, up to the peak |
| `PUSH_PEAK_DEPTH` | 8 | Overlap at which the push is strongest, in world units |
| `PUSH_FLOOR` | 0.25 | Fraction of the peak that the push falls to at deep overlap |
| `DAMPING` | 30 | Velocity damping |
| `SLEEP_ENERGY` / `SNAP_DISTANCE` | 0.5 / 0.1 | When the simulation sleeps |
| `WINDOW_FRACTION` | 0.1 | Size of the window that finds the busiest stretch, as a fraction of the date span |
| `TOTAL_WIDTH_MIN` / `MAX` | 20 / 400 | Limits on the width of the whole date span, in node widths |

## Tests

- Dragging (unit): the grab point is kept; a drop snaps to a cell; the dropped node wins and the overlapped neighbour moves; others spring back; a dated node moves only vertically; dragging back changes nothing; stray and non-finite calls are ignored; a restored layout is at rest at once, takes precedence, and keeps dated nodes on their date; reset glides back; `settle_now` skips the glide and does nothing while a node is held.
- Simulation (unit): starts at rest; springs bring bodies home; bodies pass each other when nothing is held; a held node pushes others away; the push's shape (rising, then falling to a floor); a held node dragged straight through another comes out the far side with both back home after release; a node parked deep inside another doesn't leave it resting inside; dated nodes are pushed only vertically; a long pause isn't a huge step.
- Grid (unit): cell round trips, touching vs. overlapping, breadth-first order, a locked x kept exactly.
- Timeline (unit): 1–2–5 steps, the busiest window setting the scale, the clamped total width, spans of one day and of millennia.
- Placement (unit): dated nodes on their midpoints and in date order, whiskers only for ranges, edge depth with a cycle, free rows nearest first and near neighbors, `{ y }` alone, the later of two overlapping nodes moving, undated nodes at the middle of their connections (one side placed, none placed, a written row kept).
- Property tests (`tests/properties.rs`) on seeded random graphs: small crowded ones, free mode, the `cg stress` shape (200 nodes), and spans of a month and of two millennia, each dragged repeatedly, often onto other nodes:
  - nothing overlaps on load or at rest, so grid reassignment never places a node on top of another;
  - dated nodes keep x at their date (the midpoint, for ranges), even while dragged;
  - no NaN; the simulation always reaches sleep, including while a node is held still;
  - the dropped node ends in the cell where it was released;
  - writing `file_changes` into the files reopens as exactly the same layout.
- e2e ([testing](testing.md), `tests/drag.spec.ts`): every test graph opens asleep with nothing overlapping; a free-mode drag snaps to the grid and the page goes idle again; the dropped node wins; a dated node moves only vertically; a 2 px press moves nothing.
- By hand: dragging feels smooth, and neighbors glide rather than jump. Say what was checked ([AGENTS.md](../../AGENTS.md) rule 7).

## Changes

- 2026-12-11: `LayoutState::settle_now()` puts every node on its anchor at once and sleeps. The app calls it after a drop and after Reset layout when the reader prefers reduced motion (`CanvasState::settle_for_reduced_motion`), so nodes don't glide home. While a node is held, others still get pushed aside, since that follows the pointer. Checked: unit (`settle_now_skips_the_glide`); e2e (`accessibility.spec.ts`: asleep the moment the button comes up, on the grid, no overlaps; Reset layout) ([M7](../roadmap.md)).
- 2026-12-09: `LayoutState::with_time_scale` lets the reader compact the timeline's horizontal scale. Unit test: positions scale by the factor and nodes that now share an x are on different rows.
- 2026-12-08: The collision push peaks at a shallow overlap and falls to a floor deeper in (`PUSH_K` 7500, `PUSH_PEAK_DEPTH`, `PUSH_FLOOR`), so a held node can be dragged through others, but nothing rests inside another. Checked in screenshots of `_feature-test` with "First event" dragged down through the stack. **60 fps not re-confirmed:** the re-run on `_stress` read a flat 30 fps with 2–5 ms of render per frame, on battery at 17% with other processes busy (the machine looks capped to 30 Hz); the 59–60 fps figure below is from before this change, and the random-graph property tests take the same time as before. Re-measure on mains power ([M3](../roadmap.md)).

- 2026-12-08: An undated node in a timeline graph starts at the nearest free cell to the middle of the nodes it is connected to, instead of a chain-length step from its causes ([M3](../roadmap.md)).

- 2026-12-08: 60 fps check: `_stress` (200 nodes, 1440×900 CSS px at 2× pixel ratio) while a node is dragged continuously for 4 s, at 0.5× and 0.2×: **59–60 fps, about 3 ms of work per frame** (layout step, scene upload and `render`) on an Apple M3 MacBook (release build, headless Chromium, ANGLE Metal). In one of three runs the 0.2× view read 56 fps, with the machine's load average near 8 ([M3](../roadmap.md)).

- 2026-12-08: Property tests on random graphs ([M3](../roadmap.md)).

- 2026-12-08: Nodes can be dragged in the app. `PUSH_K` raised from 1500 to 6000: at 1500 a held node overlapped its neighbour by two thirds of a box. Checked in `trunk serve` with screenshots of `_feature-test` held, released and at rest ([M3](../roadmap.md)).

- 2026-12-08: Dragging with the drop rule, and `changed_anchors()` ([M3](../roadmap.md)).

- 2026-12-08: The simulation (springs, footprint collision while held, damping, sleep). Drawn boxes are inset to 152×48 ([M3](../roadmap.md)).

- 2026-12-08: Auto-placement and the settle pass replace the temporary placement; overlapping authored positions are moved and reported by `cg check` ([M3](../roadmap.md)).

- 2026-12-08: The grid: cell conversion, footprint overlap and the nearest free cell ([M3](../roadmap.md)).

- 2026-12-08: The real automatic time scale (busiest span/10 window, 1–2–5 steps, clamped total width) replaces the temporary one ([M3](../roadmap.md)).

- 2026-12-08: Temporary static placement behind the M3 API: `LayoutState::new`, `positions()`, `whiskers()`, `timeline()` ([M2](../roadmap.md)).
- 2026-12-08: Empty crate with the grid sizes and one test ([M0](../roadmap.md)).
- 2026-12-08: Planned. Not yet built ([M3](../roadmap.md)).

## Gotchas

- Crowded periods (for example, many events in 1938–39) grow the graph vertically. Filters, level of detail, and the later `eras` option help.
- The automatic scale changes when dated nodes are added. Authored positions use rows (`y`), so adding nodes doesn't break existing layouts.
- An undated node's `x` in a timeline graph stays in cells, so it can drift relative to dated nodes when the scale steps. The settle pass prevents overlaps, and the author can drag it again.
- Rounding the scale down means the busiest window can get less than a node width per node (as little as 40%). Those nodes stack on more rows.
