# filters

Filters set in the [sidebar](sidebar.md). Nodes and edges that don't match are **greyed out, not hidden**, and greyed nodes stay clickable.

## Files

- `crates/app/src/filters.rs` (planned): the `Filter` type, its UI controls, and `matches(node)` / `edge_greyed(edge)`.

## How it works

**Criteria.** All active criteria must match (AND):

| Criterion | Control | A node matches if |
| --- | --- | --- |
| Category | checkboxes (or a legend click) | its category is checked; nodes without a category match when "Uncategorized" is checked |
| Kind | major / minor toggles | its kind is on |
| Date range | two-handle slider (timeline mode only) | any part of its date falls inside; undated nodes always match |
| Minimum edge strength | weak / moderate / strong | (applies to edges) the edge is at least this strong |

**Greying:**
- A non-matching node gets the greyed style ([renderer](renderer.md)).
- An edge is greyed if either end is greyed, or if it is below the minimum strength.
- Whiskers grey with their node.
- Greyed items can still be hovered and clicked.

Filter state lives in `AppState.filter`. Changing it only restyles the `Scene`; layout is untouched.

## Config / tunables

None.

## Tests

- e2e (on `_feature-test`): each criterion greys the expected nodes and edges, as reported by `window.__cgTest` ([testing](testing.md)); greyed nodes still open.

## Changes

- 2026-12-08: Planned. Not yet built ([M6](../todo/sidebar-m6-sidebar-filters-routing.md)).

## Gotchas

- Filter state is not in the URL yet ([roadmap](../roadmap.md#later)).
