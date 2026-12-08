# sidebar

The overview panel on the left. It shows the graph's thesis and essay from `overview.md`, a legend, the [filters](filters.md), and a collapsible index of every node. It always shows the overview, whichever node is selected.

## Files

- `crates/app/src/sidebar.rs` (planned): the panel, collapse, thesis, essay, legend.
- `crates/app/src/node_index.rs` (planned): the searchable index list.
- `crates/app/style.css` (planned): the `.sidebar` rules.

## How it works

The sidebar is docked on the left, about 340 px wide, and collapses to a thin tab. From top to bottom:

1. **Title and thesis:** `title`, and `thesis` from `overview.md`, set off visually as the graph's argument. The thesis is a paragraph long.
2. **Essay:** the body of `overview.md`, rendered by [viewer](viewer.md)'s `markdown.rs`. Wiki links fly to the node and open it.
3. **Legend:** each category with its swatch, plus the major, minor and root styles. Clicking a category toggles it in the filters.
4. **Filters:** see [filters](filters.md).
5. **Index** (collapsible):
   - Every node, in chronological order in timeline mode and alphabetical in free mode.
   - A search box filters the list by title.
   - Clicking an entry flies to that node and opens it.
   - It is the **accessible version of the graph**: real buttons that work with the keyboard. Focusing an entry highlights the node on the canvas and pans to it.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `--sidebar-width` | `style.css` | 340px | Panel width |

## Tests

- e2e: the thesis and essay render; a wiki link in the essay navigates; a legend click toggles a filter; index search; keyboard-only navigation through the index into the overlay and back.

## Changes

- 2026-12-08: Planned. Not yet built ([M6](../todo/sidebar-m6-sidebar-filters-routing.md)).

## Gotchas

- The overlay's padding also applies on the sidebar's side, so the graph stays visible between them.
