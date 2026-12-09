# publishing-assignment-content

Replace the placeholder graph in `content/assignment/` (the causes of the First World War) with the real assignment content, once the topic is known.

- **Feature:** `publishing` ([doc](../features/publishing.md))
- **Added:** 2026-12-09
- **Progress:** 0/3 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** `content/assignment/` holds the real graph (about 20 major and 30 minor dated causal nodes, a paragraph thesis, sources), it is live on GitHub Pages, and the ✅ **assignment ready** flag is set.

## Steps

- [ ] Write the nodes, overview, thesis and sources for the real topic
- [ ] `cg check content/*` has no errors; look at it in `trunk serve`; update `sidebar.spec.ts`'s `assignment` shape check if the title or thesis text changed
- [ ] Push (**user approves**); update the feature docs and CHANGELOG.md

## Files

- `content/assignment/`
- `e2e/tests/sidebar.spec.ts`

## Notes

- 2026-12-09: Split out of M6 so that M6 could close on the placeholder. It doesn't block M7 or M8. Linear time makes a graph with many events in a few years very wide; see the note in the roadmap's Later list about `eras`.
