# sidebar-m6-sidebar-filters-routing

The last milestone before the assignment: the sidebar (thesis, essay, legend, index), filters, routing with deep links, the landing page, and the published assignment graph.

- **Feature:** `sidebar` ([doc](../features/sidebar.md)); also [filters](../features/filters.md), [navigation](../features/navigation.md) (routing), [app-shell](../features/app-shell.md) (landing page), [publishing](../features/publishing.md) (assignment content)
- **Added:** 2026-12-08
- **Progress:** 0/10 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** ✅ **assignment ready.** The assignment graph is live on GitHub Pages; shared deep links open the right node; a keyboard-only reader can reach every node through the index.

## Steps

- [ ] Sidebar panel and collapse; title and thesis; essay with wiki links
- [ ] Legend (categories, kinds, root); a click toggles the category filter
- [ ] Filters: category, kind, date range (overlap rule), minimum edge strength; greying in the `Scene`
- [ ] Index: chronological or alphabetical, search, keyboard navigation, focus highlights and pans to the node
- [ ] Routing: `#/`, `#/<graph>`, `#/<graph>/<node>`, Back and Forward, unknown-node notice
- [ ] Landing page (`?debug` shows test graphs; one visible graph → go straight to it)
- [ ] Placeholder `content/assignment/` (about 20 major and 30 minor dated causal nodes, paragraph thesis, sources)
- [ ] Replace the placeholder with the real assignment content once the topic is known
- [ ] e2e: sidebar, filters, index, routing
- [ ] Publish (push; **user approves**); update docs, CHANGELOG and roadmap

## Files

- `crates/app/src/sidebar.rs`, `crates/app/src/node_index.rs`, `crates/app/src/filters.rs`, `crates/app/src/router.rs`, `crates/app/src/landing.rs`
- `content/assignment/`

## Notes

- 2026-12-08: The assignment topic is unknown, so the placeholder step keeps the pipeline testable until the real content exists.
- 2026-12-08: M1 added a minimal `content/assignment/overview.md` (title and thesis only), because CI's `cg check content/*` needs every graph folder to have one. The placeholder step replaces it.
