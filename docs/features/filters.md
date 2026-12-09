# filters

Filters set in the [sidebar](sidebar.md). Nodes and edges that don't match are **greyed out, not hidden**, and greyed nodes stay clickable.

## Files

- `crates/app/src/filters.rs`: the `Filter` type (`matches`, `edge_greyed`, `apply`, `toggle_category`, `set_range`, `is_default`), `date_span` and `month_label`. Pure, so it tests natively.
- `crates/app/src/sidebar.rs`: the controls (`filters_view`, `date_range_view`), the legend buttons, and the Reset filters button.
- `crates/app/src/canvas.rs`: `set_filter` stores the filter, sets `greyed` on the `Scene` and redraws.
- `crates/app/src/test_hooks.rs`: `greyed` on `nodes()` and `edges()`.
- `crates/app/style.css`: `.filter*`, `.range*`, `.legend-item.off`, `.index-entry.greyed`.
- `e2e/tests/filters.spec.ts`: the e2e scenarios.

## How it works

**Criteria.** All active criteria must match (AND):

| Criterion | Control | A node matches if |
| --- | --- | --- |
| Category | checkboxes, or a click on the legend | its category is on; nodes without a category match while "Uncategorized" is on |
| Kind | Major and Minor checkboxes | its kind is on |
| Date range | two-handle slider (dated graphs only) | any part of its date falls inside; undated nodes always match |
| Minimum edge strength | radios: every arrow, moderate and stronger, strong only | (applies to edges) the edge is at least this strong |

**Date range.** The slider spans the graph's earliest start to its latest end (`date_span`). The handles move continuously, one day per step, and the label shows year and month ("Jun 1914 – Nov 1918", `month_label`). A node matches when its `HistDate` range overlaps the selected one, ends included (`start <= hi && end >= lo`). The handles can't cross, and a selection that covers the whole span is stored as no range, so it counts as the default. Two stacked `<input type="range">` make the slider; only their thumbs take the pointer, and the lower handle is raised above the other when it is past the middle, so a pair at one end can still be pulled apart.

**Greying** (`Filter::apply`):
- A non-matching node gets `greyed` ([renderer](renderer.md)).
- An edge is greyed if either end is greyed (the renderer does this), or if it is below the minimum strength (`SceneEdge::greyed`).
- Whiskers grey with their node.
- Greyed items can still be hovered and clicked. Hover lighting and the pinned arrow work on them as on any other.
- The index's entry of a greyed node is dimmed ([sidebar](sidebar.md)).

**Reset filters.** A button at the bottom of the filters panel, shown only while some criterion differs from its default (`Filter::is_default`). One click restores every criterion.

**The legend.** A click on a category in the legend toggles it, and so does its checkbox; both read the same `Filter`, so they always agree.

Filter state is `Filter`, held in a signal that the sidebar edits; every edit calls `canvas::set_filter`, which only restyles the `Scene`. Layout is untouched, and the camera doesn't move. The filter isn't saved: it starts at the default on every page load.

## Config / tunables

None.

## Tests

- Unit (`filters.rs`): nothing greyed by default; category, uncategorized and kind; the date range's overlap rule, an end that touches a node, a full-span selection, crossed handles; the span and the month label (BCE too); weak edges below each minimum strength.
- e2e (`filters.spec.ts`, on `_feature-test` and `_feature-test-undated`): each criterion greys the expected nodes and edges, as reported by `window.__cgTest` ([testing](testing.md)), computed from the bundle; the legend and the checkboxes stay in step; undated nodes are never greyed by the date range; the handles can't cross; Reset filters restores everything; greyed nodes still open; a free graph has no date range.

## Changes

- 2026-12-08: Built ([M6](../todo/sidebar-m6-sidebar-filters-routing.md)). Checked: unit tests; e2e; a screenshot of `_feature-test` with the date range set (the nodes outside it greyed, their whiskers and arrows with them).

## Gotchas

- Filter state is not in the URL yet ([roadmap](../roadmap.md#later)).
- `Filter::apply` zips the scene's nodes with the graph's nodes (same order), so a new way of building the `Scene` must keep that order.
- In the `view!` macro, a `>` inside an attribute expression ends the tag. Compute comparisons outside it (`lo_on_top` in `date_range_view`).
