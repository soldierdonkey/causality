# sidebar-m6-sidebar-filters-routing

The last milestone before the assignment: the sidebar (thesis, essay, legend, index), filters, routing with deep links, the landing page, and the published assignment graph.

- **Feature:** `sidebar` ([doc](../features/sidebar.md)); also [filters](../features/filters.md), [navigation](../features/navigation.md) (routing), [app-shell](../features/app-shell.md) (landing page), [publishing](../features/publishing.md) (assignment content)
- **Added:** 2026-12-08
- **Progress:** 0/9 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** the app is live on GitHub Pages with the placeholder `content/assignment/` graph; shared deep links open the right node; a keyboard-only reader can reach every node through the index. The ✅ **assignment ready** flag moves to the follow-up todo that puts the real content in (see Decisions).

## Decisions

Settled on 2026-12-08. Change them here if the plan changes.

| Topic | Decision |
| --- | --- |
| Placeholder topic | Real, well-known history with real dates and real sources (for example the causes of the First World War), so it reads well on the live site and checks accuracy. Not lorem-style filler. |
| Sidebar state | Open by default. The collapse state is remembered in localStorage (key `cg.sidebar.open`). |
| Index order | In a dated graph: dated nodes in date order (a range sorts by its start), then undated nodes alphabetically; ties on the same date are broken by title. In free mode: alphabetical. |
| Date-range slider | Spans the graph's earliest start to its latest end. The handles move continuously and the label shows year and month. |
| Reset filters | A "Reset filters" button in the filters panel, shown only while a criterion differs from its default. One click restores every criterion. |
| Index focus pan | Focusing an index entry highlights the node. If the node is off-screen, the camera pans the shortest way to bring it into view, without changing zoom. An on-screen node doesn't move the view. Enter flies to it and opens it. |
| Focus return | When the overlay closes, focus returns to the index entry that opened the node, if it was opened from the index. Other openers (canvas click, wiki link) return focus to the canvas area. |
| What "done" means | M6 closes on the placeholder graph. Replacing it with the real assignment content, once the topic is known, is a separate follow-up todo that carries the ✅ "assignment ready" flag; it does not block M6, M7 or M8. |
| Routing model | The URL hash is the source of truth. `router.rs` listens to `hashchange`, and a change drives `AppState` (`selected`, the overlay, the fly-to). Navigation actions only set the hash. A change of graph id does a full `location.reload()`, so no renderer, layout or persistence teardown is needed. |
| Landing redirect | With exactly one visible graph, `#/` replaces itself with `#/<graph>` (replace, not push), so Back never loops back to `#/`. |
| Sidebar and canvas layout | The canvas fills the area to the right of the sidebar (flex sibling, not an overlay). Collapsing or expanding the sidebar resizes the canvas, and the camera offset is adjusted so nodes keep their screen position (the sidebar's width is added to or removed from the camera's screen offset). The overlay is positioned inside the canvas area. |

## Steps

- [ ] Sidebar panel and collapse (the canvas resizes; the camera offset keeps nodes in place); title and thesis; essay with wiki links
- [ ] Legend (categories, kinds, root); a click toggles the category filter
- [ ] Filters: category, kind, date range (overlap rule), minimum edge strength; a Reset filters button; greying in the `Scene`
- [ ] Index: chronological (undated last) or alphabetical, search, keyboard navigation, focus highlights and pans to the node only if off-screen, focus returns to the entry after the overlay closes
- [ ] Routing: `#/`, `#/<graph>`, `#/<graph>/<node>`; the hash drives the state (`hashchange`), a graph change reloads the page; Back and Forward; unknown-node notice
- [ ] Landing page (`?debug` shows test graphs; one visible graph → `#/` replaces itself with `#/<graph>`)
- [ ] Placeholder `content/assignment/` (real well-known history: about 20 major and 30 minor dated causal nodes, paragraph thesis, real sources)
- [ ] e2e: sidebar, filters, index, routing
- [ ] Publish (push; **user approves**); update docs, CHANGELOG and roadmap

## Files

- `crates/app/src/sidebar.rs`, `crates/app/src/node_index.rs`, `crates/app/src/filters.rs`, `crates/app/src/router.rs`, `crates/app/src/landing.rs`
- `content/assignment/`

## Notes

- 2026-12-08: What "done" means: considered closing on the placeholder with the real content in a follow-up todo, keeping M6 open until the real content, and publishing the placeholder with the real-content step as an unchecked tail. Chose the follow-up todo, because each todo stays finishable and the "assignment ready" flag stays attached to what makes it true.
- 2026-12-08: Routing model: considered the hash as the source of truth with a reload on graph change, state as the source of truth with the URL mirrored, and a hybrid with `pushState`. Chose the hash as the source, because it is already how the graph is chosen, it has one data-flow direction, and graph switches are rare enough for a reload.
- 2026-12-08: Sidebar and canvas layout: considered a canvas that shrinks beside the sidebar, a full-window canvas with the sidebar floating over it (camera inset), and shrinking with an overlay fallback on narrow windows. Chose the shrinking canvas, because the camera, picking and overlay code keep working in the canvas's own coordinates; the user added a camera offset adjustment on collapse so the view doesn't jump.
- 2026-12-08: The assignment topic is unknown, so the placeholder step keeps the pipeline testable until the real content exists.
- 2026-12-08: M1 added a minimal `content/assignment/overview.md` (title and thesis only), because CI's `cg check content/*` needs every graph folder to have one. The placeholder step replaces it.
