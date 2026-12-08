# viewer-m4-overlay

The Markdown overlay with the "diving into the node" transition.

- **Feature:** `viewer` ([doc](../features/viewer.md))
- **Added:** 2026-12-08
- **Progress:** 0/8 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** clicking a node opens its overlay with the zoom transition, Esc or an empty-margin click reverses it, and the transition reads as "diving into the node".

## Steps

- [ ] `markdown.rs`: pulldown-cmark, wiki links, image paths, HTML escaped
- [ ] Panel layout: header (title, date, category chip, minor tag), body, sources, footer lists with `relation` wording
- [ ] Short panel for minor nodes without a body
- [ ] Open sequence: camera zoom into the node + FLIP from the node's screen rectangle + dimming and blur of the background
- [ ] Close sequence (reverse), back to the previous camera view
- [ ] Margin clicks: empty space closes (node and arrow navigation come in M5)
- [ ] Reduced motion; dialog role, focus trap, focus return
- [ ] e2e: open, close, minor node, sources, images; check the feel by hand; update docs and CHANGELOG

## Files

- `crates/app/src/overlay.rs`, `crates/app/src/markdown.rs`, `crates/app/style.css`

## Notes
