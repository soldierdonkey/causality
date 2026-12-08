# layout-m3-timeline-and-drag

Replace the temporary placement with the real layout: timeline mapping, grid, auto-placement, physics and dragging. Save positions in localStorage, and let authors write them back into the `.md` files.

- **Feature:** `layout` ([doc](../features/layout.md)); also [persistence](../features/persistence.md), [content-model](../features/content-model.md) (write-back), [cli](../features/cli.md) (`apply-layout`)
- **Added:** 2026-12-08
- **Progress:** 0/11 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:**
  - dragging feels smooth;
  - nothing overlaps at rest;
  - dated nodes never leave their date;
  - a downloaded layout is identical to the original files except for the position lines.

## Steps

- [ ] Timeline mapping: linear automatic scale, midpoint for ranges, `whiskers()`
- [ ] Grid: cell conversion, nearest free cell (breadth-first search)
- [ ] Auto-placement (dated, undated-in-timeline, free mode) and the settle pass
- [ ] Simulation: anchor spring, rectangle collision (vertical only for dated nodes), damping, fixed step, sleep
- [ ] Drag: pin, x locked for dated nodes, release rules (snap, spring back, reassign on collision), `changed_anchors()`
- [ ] Wire into the app: click vs. drag threshold; redraw while awake
- [ ] Layout tests (the list in the [layout doc](../features/layout.md#tests))
- [ ] localStorage save and load, and Reset layout
- [ ] `content-model` write-back plus byte-for-byte round-trip tests
- [ ] Download layout (zip + upload-instructions dialog) and `cg apply-layout`
- [ ] e2e: drag, reload, persists, reset; zip contents. Check `_stress` at 60 fps while dragging. Update docs and CHANGELOG.

## Files

- `crates/layout/src/*.rs`
- `crates/content-model/src/writeback.rs`
- `crates/cli/src/apply_layout.rs`
- `crates/app/src/persistence.rs`, `crates/app/src/canvas.rs`

## Notes

- 2026-12-08: Open Question R1 (whiskers in collisions) in [decisions](../decisions.md) affects the collision step. The default (box only) is assumed.
