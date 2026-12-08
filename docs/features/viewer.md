# viewer

The overlay that shows a node's Markdown. Opening it should feel like the camera diving into the node: the panel grows out of the node's box, and the graph stays visible around it. The viewer is read-only.

## Files

- `crates/app/src/overlay.rs` (planned): the overlay component, the open and close sequence, margin clicks.
- `crates/app/src/markdown.rs` (planned): pulldown-cmark → HTML, wiki links, image paths. The [sidebar](sidebar.md) uses it too.
- `crates/app/style.css` (planned): the `.overlay` rules and transitions.

## How it works

**Open sequence**, about 450 ms:
1. **0–300 ms:** the camera animates (ease-in-cubic) to center the node, zooming until the node's box roughly fills the area where the panel will sit.
2. **180–450 ms:** the DOM panel animates from the node's *current screen rectangle* to its final padded rectangle. This uses the FLIP technique: CSS `transform` and `border-radius` only, so the GPU does the work. The panel starts in the node's fill color and fades to the paper color, then the content fades in.
3. Meanwhile, the canvas behind dims slightly and blurs (`backdrop-filter`). It stays visible in the margins.

Closing (Esc, ✕, or a click on empty margin) plays the sequence in reverse: the panel shrinks back into the node, and the camera returns to its previous view. With reduced motion, both are a 150 ms crossfade.

**Panel layout.** Padding of `clamp(24px, 6vw, 96px)` on every side keeps the zoomed graph visible. From top to bottom:
1. The title, the date in readable form, a category chip, and a "minor" tag where it applies.
2. The rendered Markdown body.
3. **Sources**, if any.
4. A footer with **← Caused by** and **Led to →** lists. These headings can be renamed per graph through `relation` in `overview.md` ([data-map](../data-map.md#overviewmd)). Each item shows the other node's title and the edge label, and clicking it navigates ([navigation](navigation.md)).

A minor node with no body still opens, as a short panel with the date, sources and connections.

**Markdown.**
- pulldown-cmark renders CommonMark to HTML.
- Wiki links `[[id]]` and `[[id|text]]` become links that navigate to that node.
- Image paths have already been rewritten by `cg bundle`.
- Raw HTML in the Markdown is escaped, not rendered.

**Clicks in the margin:**

| Click | Result |
| --- | --- |
| a node | Navigates to that node |
| an arrow | Navigates ([navigation](navigation.md)) |
| empty space | Closes the overlay |

**Accessibility.** The panel is a `role="dialog"` with `aria-modal`. Focus is trapped inside it, Esc closes it, and focus returns afterwards to the index entry or node that opened it.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `--overlay-pad` | `style.css` | `clamp(24px, 6vw, 96px)` | Margin around the panel |
| open / close timings | `overlay.rs` | 300 / 180–450 ms | The animation phases above |

## Tests

- e2e: open by click and by deep link; close with Esc, ✕, and an empty-margin click; minor node without a body; sources render; images load; wiki link navigates; renamed `relation` headings (from `_feature-test`).
- By hand: the transition reads as "diving into the node", and the reverse animation returns to the same view.

## Changes

- 2026-12-08: Planned. Not yet built ([M4](../todo/viewer-m4-overlay.md)).

## Gotchas

- Animate only `transform` and `opacity`, never width or height. The Rust side sets the start and end states, and CSS does the animation.
- In M4, clicks in the margin only close the overlay. Navigation in the margin arrives in [M5](../todo/navigation-m5-arrows-and-fly-to.md).
