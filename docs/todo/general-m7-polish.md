# general-m7-polish

Polish after the assignment: accessibility, reduced motion, visual tuning, performance headroom, and the round-3 open questions.

- **Feature:** `general`
- **Added:** 2026-12-08
- **Progress:** 0/5 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** a keyboard-only walkthrough of `_feature-test` works end to end, and `_stress` holds 60 fps with headroom.

## Steps

- [ ] Accessibility pass: keyboard-only walkthrough, screen-reader check of the index and overlay, contrast of the category colors
- [ ] Reduced-motion audit of every animation
- [ ] Visual tuning: edge bend, level-of-detail thresholds, whisker opacity, typography
- [ ] Performance: profile `_stress`; reduce WASM size (`wasm-opt -Oz`)
- [ ] Revisit Open Questions R2–R3 in [decisions](../decisions.md) with real content (`/resolve docs/decisions.md`)

## Files

- `crates/app/`, `crates/renderer/`, `crates/layout/`

## Notes
