# accessibility

How the app meets WCAG 2.2 AA ([decisions](../decisions.md)): contrast, keyboard use, reduced motion and screen readers. It is a thread through other features, so this doc lists what each one does for it and what has been checked.

## Files

- `crates/app/style.css`: text colors (all at least 4.5:1 on the colors they sit on, including the struck-through legend item and dimmed index entries), focus outlines (`#2e86c1`, 3.6:1 on the page).
- `crates/renderer/src/nodes.rs`: `contrasting()` picks a major node's title color ([renderer](renderer.md)).
- `crates/content-model/src/contrast.rs`: the `cg check` warning for category colors ([content-model](content-model.md)).
- `crates/layout/src/drag.rs`, `crates/app/src/canvas.rs`: `settle_now`, `settle_for_reduced_motion` ([layout](layout.md)).
- `e2e/tests/accessibility.spec.ts`: the scenarios below.

## How it works

**Contrast** (4.5:1 for text, 3:1 for non-text UI colors).
- *Category colors* are the author's. `cg check` warns when one has under 3:1 against the page background `#f7f5f0`, with a darker color to try. The renderer never recolors. The default grey for nodes with no color is `NEUTRAL_GREY` (`#868c95`, 3.1:1).
- *Titles on a major node* are white if that has 4.5:1 on the fill, else near-black.
- *Minor nodes*: near-black on a fill that is 85% white, so always readable; the colored border carries the category.
- *DOM text* is checked by the e2e scenario below on the sidebar and the overlay, with one category switched off. The tooltip and the `?debug` readout are light on dark (11:1).
- Not checked: greyed and dimmed *canvas* nodes (opacity 0.25–0.3) are inactive on purpose; gridlines, whiskers and edges are decoration, and their meaning is also in the overlay's lists and the index.

**Keyboard.** The sidebar's [index](sidebar.md) is the keyboard route to every node: Tab to the list, arrows, Enter opens the node, and the overlay's arrow buttons and lists walk the connections ([navigation](navigation.md)). Esc closes and focus returns to the entry, or to the entry the reader came from if the search has hidden the node they ended on. Dragging nodes, pinning an arrow and zooming are pointer-only. They change the view, not what can be read, but a keyboard user can't rearrange a layout. That is a known gap.

**Reduced motion** (`prefers-reduced-motion: reduce`, no manual toggle). See [app-shell](app-shell.md#how-it-works): the overlay crossfades over 150 ms, and the fly-to, the reveal pan, and the settling after a drop or reset jump. The sidebar's collapse and camera shift are instant already.

**Screen readers.** The canvas is `aria-hidden`; the index and overlay are DOM. The index entries are buttons named "title, date, category"; the overlay is a modal `<dialog>` labelled by its title, with focus trapped inside.

## Config / tunables

None.

## Tests

- Unit: `contrast.rs`, the title-contrast grid in `nodes.rs`, `settle_now`.
- e2e (`accessibility.spec.ts`): a keyboard-only walkthrough of `_feature-test` (Tab order through the sidebar with no trap and one tab stop for the list; a legend button toggled with Space and Enter; search, ArrowDown and Enter open a node; Tab reaches a connection button and Enter hops; Esc closes with focus back in the list); the index opens a node from the keyboard; text contrast of the sidebar and the overlay on `_feature-test` and `assignment`; with reduced motion, a drop and Reset layout settle at once, and an off-screen entry's focus brings it in with a jump.
- By hand: VoiceOver on macOS on `_feature-test` and `assignment`, reported fine by the user on 2026-12-11 (which browsers and which parts were walked wasn't recorded). **Not checked:** the system reduced-motion setting in a real browser, and VoiceOver on iOS or Windows screen readers.

## Changes

- 2026-12-11: Contrast pass: `cg check` warning, major-node titles, DOM text colors that were under 4.5:1 (`.legend-item.off` 3.7, `.index-entry.greyed` 3.0, `.index-date` 4.3 on hover) now at least 4.5. Reduced-motion audit ([app-shell](app-shell.md)). Keyboard walkthrough and the contrast checks are e2e scenarios, which fail on the old CSS and code. VoiceOver on macOS was checked by the user the same day ([M7](../roadmap.md)).

## Gotchas

- The e2e contrast check composites translucent backgrounds over the page color; a new element with an image or gradient behind text isn't covered.
- A color in `style.css` for text must be checked against `#f7f5f0`, `#fffdf9` (overlay paper), `#eeebe3` (hover) and white.
