# general-m7-polish

Polish after the assignment: accessibility, reduced motion, visual tuning, performance headroom, and the round-3 open questions.

- **Feature:** `general`
- **Added:** 2026-12-08
- **Progress:** 3/5 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** a keyboard-only walkthrough of `_feature-test` works end to end, and `_stress` holds 60 fps with headroom.

## Decisions

Settled on 2026-12-11. Change them here if the plan changes.

| Topic | Decision |
| --- | --- |
| Accessibility standard | WCAG 2.2 AA: 4.5:1 for text, 3:1 for non-text UI colors |
| Category-color contrast | `cg check` warns when an author's category color fails 3:1 against the background, with a message that tells the author what to change. The default palette in code is fixed by hand. The renderer never recolors silently. The rule is optional and has a default, per AGENTS rule 9 (update [data-map](../data-map.md), the linter and `content/_feature-test/`). |
| Screen-reader check | By hand with VoiceOver on macOS (Safari and Chrome), on `_feature-test` and `assignment`. Record what was and wasn't checked in the feature docs. |
| Reduced motion | The audit covers every animation: overlay, fly-to, reveal pan, sidebar camera shift and drag physics. Under `prefers-reduced-motion` each becomes an instant jump or the existing 150 ms crossfade ([app-shell](../features/app-shell.md)). No manual toggle. |
| Visual tuning | Tuned on `content/assignment/` (45 nodes) and checked on `content/_stress/` (200 nodes). Done when the user signs off on screenshots. |
| Performance budget | `render()` ≤ 4 ms per frame on `_stress` (now 0.4–0.7 ms), and WASM ≤ 2.6 MB before compression after `wasm-opt -Oz` (1.8 MB at M0, 2.5 MB on 2026-12-11; raised from 1.5 MB, since `wgpu` alone is about 1 MB of it). Record both in the feature docs' Changes. |
| R2: approximate dates on the canvas | Label only: "c." shows in the viewer's date label, and the canvas draws the node like an exact date. |
| R3: placement of ranged nodes | Midpoint always; no `anchor` option. The whisker already shows the start. Add an optional field later if real content needs it. |

## Steps

- [ ] Accessibility pass: keyboard-only walkthrough, VoiceOver check of the index and overlay, WCAG 2.2 AA contrast of the category colors with a new `cg check` warning
- [x] Reduced-motion audit of every animation: overlay, fly-to, reveal pan, sidebar camera shift, drag physics (only the settle after a drop and Reset layout needed a change; by-hand check with the system setting still to do)
- [ ] Visual tuning on `assignment` and `_stress`: edge bend, level-of-detail thresholds, whisker opacity, typography
- [x] Performance: profile `_stress` (`render()` ≤ 4 ms); keep WASM within budget with `wasm-opt -Oz` (≤ 2.6 MB before compression; 60 fps on a real GPU still to check by hand)
- [x] Revisit Open Questions R2–R3 in [decisions](../decisions.md): resolved on 2026-12-11, no code change

## Files

- `crates/app/`, `crates/renderer/`, `crates/layout/`
- `crates/content-model/`, `crates/cli/`, `docs/data-map.md`, `content/_feature-test/` (contrast warning)

## Notes

- 2026-12-11: Accessibility pass, done: the `cg check` warning, title contrast, DOM text contrast, and a keyboard-only e2e walkthrough ([accessibility](../features/accessibility.md)). Left: VoiceOver by hand (Safari and Chrome, `_feature-test` and `assignment`), so the step stays open.
- 2026-12-11: Performance: `render()` is 2.2 ms on `_stress`, inside the 4 ms budget. WASM is 2.5 MB against a 1.5 MB budget: `naga`, `wgpu_core` and `wgpu_hal` are about 1 MB of it, which `wgpu` on WebGL2 needs to compile WGSL at run time. `panic = "abort"` saves nothing. Reaching 1.5 MB means replacing `wgpu` with raw WebGL2 and GLSL, a rewrite of `renderer`, or raising the budget (it is 1.0 MB gzipped). Decided the same day: the budget is now 2.6 MB, and the step is done.
- 2026-12-11: Visual tuning: screenshots of `assignment` (fit and zoomed) and `_stress` look sound, with no change made. The step needs the user's sign-off on screenshots, so it stays open.
- 2026-12-11: R2: considered label only, dotted whisker caps, and a soft node edge. Chose label only, because the assignment is fully dated and it needs no renderer work.
- 2026-12-11: R3: considered no option, a per-node `anchor: start | middle | end`, and a graph-wide setting. Chose no option, because the final node list needs no start-anchored range and an optional field can be added later without breaking content.
- 2026-12-11: Category-color contrast: considered a linter warning, a one-time manual fix, and automatic recoloring in the renderer. Chose the linter warning, because authors are non-programmers who pick their own colors and a one-time fix would let the problem return, while silent recoloring changes what they wrote.
