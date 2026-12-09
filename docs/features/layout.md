# layout

The `cg-layout` crate. It turns a `Graph` into node positions and keeps them moving. It handles timeline mapping, the invisible grid, auto-placement, physics, and the drag rules. It does no rendering and has no web dependencies.

## Files

- `crates/layout/Cargo.toml`: depends only on `cg-content-model`.
- `crates/layout/src/lib.rs`: the grid sizes `CELL_W`, `CELL_H`, `NODE_W`, `NODE_H`; `LayoutState` with `new`, `positions`, `whiskers` and `timeline` (a temporary static placement until M3, below); `Timeline` (date ↔ x) and `Whisker`. Planned for M3: `step`, `drag_start`, `drag_move`, `drag_end`, `is_asleep`.
- `crates/layout/src/timeline.rs` (planned): date → x, and the automatic scale.
- `crates/layout/src/grid.rs` (planned): converts between cells and world units; nearest-free-cell search.
- `crates/layout/src/place.rs` (planned): auto-placement of nodes with no position.
- `crates/layout/src/sim.rs` (planned): bodies, forces, fixed timestep, sleep.
- `crates/layout/src/drag.rs` (planned): pinning, axis locking, and the release rules.

## How it works

**Temporary placement (M2, until M3).** `LayoutState::new(&graph)` places every node once, with no physics:
- Dated x: a linear scale that gives the full date span about 200 world units per dated node (`UNITS_PER_NODE`), clamped to 2–2000 units per year, with the middle of the span at x = 0. Each node sits on its date's `midpoint()`.
- Undated x (both modes): the authored `x` in cells if there is one, else edge depth × 2 node widths. Edge depth is the longest chain of causes; edges that close a cycle are dropped by a depth-first search from nodes with no causes.
- y: the authored row (`position.y` × `CELL_H`), else the first row from the top, in file order, where the box overlaps nothing placed so far (with an 8-unit gap).
- A position is the **center** of the box.
- Authored rows can still overlap, and dense periods squeeze together; M3's collisions fix both.

**Modes.** In timeline mode (`Graph.timeline == true`), x means time. In free mode, both axes are free.

**Timeline mapping.**
- The scale is **linear**: a fixed number of world units per year.
- It is chosen automatically so the busiest stretch fits: the target is an average horizontal spacing of at least one node width in the busiest decade, clamped to a minimum and maximum.
- A single-date node is centered on its date. A ranged node is centered on its range's `midpoint()`.
- `whiskers()` returns each ranged node's start and end x, which the [renderer](renderer.md) draws as `|---[node]---|`. Only the box counts for collisions ([decisions](../decisions.md), Open Question R1).

**Grid.** One cell is 40×28 world units, and a node is 160×56 (4×2 cells).
- Anchors snap to cells on both axes in free mode, and on y only in timeline mode, where x stays exactly at the date.
- Authored positions are in cells ([data-map](../data-map.md#positions-and-the-grid)).

**Auto-placement**, for nodes with no position, runs in date order:
- A dated node goes to the nearest free row near the average y of its connected neighbors.
- An undated node in a timeline graph gets an x between its causes and its effects.
- In free mode, placement works left to right by edge depth.
- A settle pass then removes any overlaps.

**Physics.** Each body has `pos`, `vel`, `anchor` and `pinned`. The simulation steps at a fixed 1/120 s, with an accumulator to keep the step constant:
1. An **anchor spring** pulls each body toward its anchor.
2. **Rectangle collision** pushes apart any two boxes closer than the gap, using a spatial hash. In timeline mode, dated nodes are pushed **vertically only**.
3. **Damping** stops oscillation.
4. The simulation **sleeps** when total kinetic energy falls below a threshold. `is_asleep()` lets the app stop redrawing.

**Dragging:**
- `drag_start` pins the node.
- `drag_move` follows the pointer. In timeline mode, a dated node's x is locked, so it only moves vertically. Nodes in its path are pushed aside by the collision force.
- `drag_end`:
  1. The dragged node's anchor snaps to the nearest free cell.
  2. Every other node springs back to its own anchor, *unless* that anchor now overlaps the dropped node.
  3. In that case, the node's anchor moves to the nearest free cell (a breadth-first search outward), and the node glides there.
  4. `changed_anchors()` reports what moved, for [persistence](persistence.md).

Readers and authors drag the same way. There is no separate layout mode.

**Eras (later).** An optional `eras` list may later stretch or squeeze chosen periods. It must be additive: graphs without it stay linear ([roadmap](../roadmap.md#later)).

## Config / tunables

These are constants in `crates/layout/src/lib.rs`, tuned by feel during M3.

| Key | Default | Effect |
| --- | --- | --- |
| `NODE_SIZE` | 160×56 | Node box in world units |
| `CELL` | 40×28 | Grid cell |
| `DT` | 1/120 s | Simulation step |
| `ANCHOR_K` | tune | Strength of the spring toward the anchor |
| `COLLISION_GAP` | 8 | Minimum space between boxes |
| `DAMPING` | tune | Velocity damping |
| `SLEEP_ENERGY` | tune | Total kinetic energy below which the simulation sleeps |
| `UNITS_PER_YEAR_MIN` / `MAX` | tune | Limits on the automatic scale |

## Tests

- Temporary placement (unit): dated nodes on their midpoints and in date order, whiskers only for ranges, the clamped scale, edge depth with a cycle, first free row.
- No NaN; the simulation always reaches sleep.
- No overlaps after settling.
- Dated nodes keep x at their date (the midpoint, for ranges), even while dragged.
- Grid reassignment never places a node on top of another.
- Property tests on random graphs, including the `cg stress` shape.
- By hand: dragging feels smooth, and neighbors glide rather than jump. Say what was checked ([AGENTS.md](../../AGENTS.md) rule 7).

## Changes

- 2026-12-08: Temporary static placement behind the M3 API: `LayoutState::new`, `positions()`, `whiskers()`, `timeline()` ([M2](../todo/renderer-m2-draw-graph.md)).
- 2026-12-08: Empty crate with the grid sizes and one test ([M0](../roadmap.md)).
- 2026-12-08: Planned. Not yet built ([M3](../todo/layout-m3-timeline-and-drag.md)).

## Gotchas

- Crowded periods (for example, many events in 1938–39) grow the graph vertically. Filters, level of detail, and the later `eras` option help.
- The automatic scale changes when dated nodes are added. Authored positions use rows (`y`), so adding nodes doesn't break existing layouts.
