# Data map

What each kind of data **contains** and what **format** it is in. For *where* the code that reads it lives, see [feature-map.md](feature-map.md); this page doesn't repeat that. The author guide ([AUTHORING.md](../AUTHORING.md)) explains the author-facing parts in plain language; update it when a field changes. This page is the exact spec.

---

## Reading this page

There are three kinds of data:

| Kind | Who writes it | Tracked in git |
| --- | --- | --- |
| **Content** (`content/<graph>/`) | Authors, by hand | yes |
| **Generated** (bundle, stress graph) | `cg bundle`, `cg stress` | no |
| **Reader-local** (localStorage, layout download) | The app, in the reader's browser | no |

## Overview

| Data | Location | Format | Written by | Read by |
| --- | --- | --- | --- | --- |
| Node file | `content/<graph>/nodes/*.md` | YAML front matter + Markdown | author | `cg`, then the app (through the bundle) |
| Overview | `content/<graph>/overview.md` | YAML front matter + Markdown | author | same |
| Images | `content/<graph>/images/*` (any relative path) | image files | author | copied by `cg bundle` |
| Graph bundle | `crates/app/graphs/<graph>.json` | JSON | `cg bundle` | app |
| Graph list | `crates/app/graphs/index.json` | JSON | `cg bundle` | app (landing page) |
| Saved layout | browser localStorage, key `cg:layout:<graph-id>` | JSON | app | app |
| Sidebar state | browser localStorage, key `cg.sidebar.open` | `"true"` or `"false"` | app | app ([sidebar](features/sidebar.md)) |
| Layout download | `<graph-id>-layout.zip` | zip of `.md` files + `layout.json` | app | author (upload to GitHub), `cg apply-layout` |

---

## Graph folder

```
content/<graph-id>/          # the folder name is the graph id, and appears in the URL
  overview.md                # required
  nodes/                     # one .md per node; subfolders are allowed and ignored for ids
    treaty-of-versailles.md
  images/                    # optional; any relative path works
```

Each graph is self-contained: no links cross graphs. Folders whose names start with `_` are test graphs, hidden from the landing page unless `?debug` is set.

## Node file

```markdown
---
title: Treaty of Versailles
kind: major
date: 1919-06-28
category: political
position: { y: 4 }
leads_to:
  - target: weimar-hyperinflation
    label: Reparations burden
    strength: strong
  - target: rise-of-nazi-party
    label: National humiliation and the "stab in the back" myth
sources:
  - "MacMillan, Margaret. *Paris 1919*. Random House, 2002."
  - "[Avalon Project: Treaty text](https://avalon.law.yale.edu/subject_menus/versailles_menu.asp)"
---

The Treaty of Versailles formally ended World War I...

![Signing in the Hall of Mirrors](../images/versailles-signing.jpg)

See also [[league-of-nations]].
```

| Field | Type | Required | Default | Notes |
| --- | --- | --- | --- | --- |
| `title` | string | yes | — | Shown in the node box (two lines, then "…") and in the overlay |
| `id` | kebab-case string | no | file name without `.md` | Must be unique within the graph. Renaming the file changes the id. |
| `kind` | `major` \| `minor` | no | `major` | Same size, different style ([renderer](features/renderer.md)). Minor nodes may have no body. |
| `date` | date ([Dates](#dates)) | no | none | If any node in the graph has a date, the graph is in timeline mode |
| `category` | name from `overview.md` | no | none | Sets the color. Use either `category` or `color`. |
| `color` | `"#rrggbb"` | no | neutral grey | A raw color, for one-off nodes. `cg check` warns if it is hard to see against the page ([colors](#colors)). |
| `position` | [Positions](#positions-and-the-grid) | no | auto-placed | In grid cells |
| `leads_to` | list of [edges](#edges) | no | `[]` | Outgoing edges: this node is the cause |
| `caused_by` | list of [edges](#edges) | no | `[]` | Incoming edges: this node is the effect |
| `sources` | list of Markdown strings | no | `[]` | Shown at the bottom of the overlay |

The body is CommonMark. It also supports:
- **Wiki links** `[[node-id]]` and `[[node-id|shown text]]`. They show the text you gave, or else the target node's title. (In the viewer they are links that open that node.)
- **Links** `[text](https://…)`. Only `http`, `https` and `mailto` links work: they open in a new tab. Any other link shows just its text.
- **Raw HTML** is not rendered: it is shown as text.
- **Images**, with paths relative to the node file. `cg bundle` copies them. The image must be inside the graph folder; web addresses are left as they are.

## Edges

Each item in `leads_to` or `caused_by`:

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `target` | node id | yes | In `caused_by`, this is the *cause* (the other end of the edge) |
| `label` | string | no | Shown on hover and in the overlay's lists |
| `strength` | `weak` \| `moderate` \| `strong` | no | Default `moderate`. Drawn as thin and dashed, normal, or thick. |

Merging rules:
- A `leads_to` entry in A and a `caused_by` entry in B that both describe A→B become **one edge**.
- If their labels differ, the linter warns and the `leads_to` label is used. The same rule applies to `strength`. A label or strength given on only one side is used.
- Cycles are allowed. Both A→B and B→A may exist.

## Dates

| Input | Meaning |
| --- | --- |
| `1919-06-28` | exact day |
| `1929-10` | month precision |
| `1933` | year precision |
| `1914..1918`, `1942-08-23..1943-02-02` | range (the two ends can have different precision) |
| `c. 1890`, `c. 1890..1900` | approximate |
| `44 BCE`, `-44`, `-44-03-15` | BCE. A negative year means BCE, with **no year 0** ([decisions](decisions.md)). |

Also accepted: `ca.` and `circa` for `c.`; `BC` and `B.C.` for `BCE`; `CE` and `AD` after a year (they change nothing); spaces around `..`; months and days without a leading zero (`1919-6-8`). A YAML number (`date: 1933`, `date: -44`) is read like the same text.

Each date parses to a `HistDate` (`{ start, end, precision, approximate }`) as described in [content-model](features/content-model.md).
- The overlay shows dates in readable form ("c. 1890", "Aug 1942 – Feb 1943").
- On the canvas, a ranged node is centered on its range's midpoint and draws a whisker from start to end ([layout](features/layout.md)).

## Colors

A node's color (a category's, or its own `color`) is drawn as the box's fill (major) or its border (minor), so it has to stand out from the page background `#f7f5f0`. `cg check` warns when a color has less than 3:1 contrast against it (WCAG 2.2 AA for non-text colors), for example a pale yellow, and suggests a darker color of the same hue. The warning doesn't fail the check, and the color is drawn as written. Titles on a major node are white or near-black, whichever reads better on the fill, so any color keeps its title readable.

## Positions and the grid

Positions are in **grid cells**: whole numbers, so authors don't need to handle world coordinates. One cell is 40×28 world units, and a node is 160×56 (4×2 cells).

| Form | Meaning |
| --- | --- |
| `position: { y: 4 }` | Row only. Use it for dated nodes in timeline mode, where x comes from the date. |
| `position: { x: 10, y: 4 }` or `position: [10, 4]` | Both coordinates. Use it in free mode, or for undated nodes in timeline mode. |
| *(absent)* | Auto-placed ([layout](features/layout.md)) |

If two authored positions overlap, the later node (by date, then file order) is moved to the nearest free cell, and `cg check` warns: "`a` and `b` overlap on row 4; `b` will be moved." Positions are the **center** of the box, so two nodes at the same x need rows at least 2 apart.

If a dated node in timeline mode gives an `x`, the linter warns and the `x` is ignored. The [layout download](#layout-download) writes `{ y }` or `{ x, y }` to match these rules.

## `overview.md`

```markdown
---
title: What caused World War II?
thesis: >
  World War II grew less from Hitler's ambitions alone than from a chain of
  failures that made those ambitions achievable. The Treaty of Versailles
  imposed a peace harsh enough to breed lasting resentment in Germany but too
  weak to prevent its recovery. The Great Depression then wiped out the
  economic and political middle ground that Weimar democracy depended on,
  turning that resentment into votes for the Nazi Party. Finally, Britain and
  France, exhausted by the last war and unsure of each other, chose
  appeasement over confrontation until the invasion of Poland left them no
  choice.
root: invasion-of-poland
categories:
  political: "#b03a2e"
  economic:  "#2e86c1"
  military:  "#566573"
  social:    "#b9770e"
relation:
  outgoing: Led to
  incoming: Caused by
---

Essay: context, argument, reading guide, bibliography. Wiki links work here too.
```

| Field | Type | Required | Default | Notes |
| --- | --- | --- | --- | --- |
| `title` | string | yes | — | Graph title: sidebar heading, browser tab, landing page |
| `thesis` | string (a paragraph) | no | none | Shown at the top of the sidebar, in italics, set off as the graph's argument. Inline Markdown works: `*emphasis*` (shown upright), `**bold**`, links and wiki links. Write it as a `>` block as above: a plain value that starts with `*` is not valid YAML. |
| `root` | node id | no | none | Highlighted node; the camera starts centered on it. Without it, the first view fits the whole graph. |
| `watermark` | `true` / `false` | no | `true` | Shows the small "Made with Causality." credit, bottom right, linking to the project. `watermark: false` removes it. `yes`/`no` and `on`/`off` also work; anything else is an error. |
| `categories` | map of name → `"#rrggbb"` | no | `{}` | Legend entries and node colors. `cg check` warns if a color is hard to see against the page ([colors](#colors)). |
| `relation.outgoing` | string | no | `Led to` | Heading of the overlay's outgoing list. Example for a battles graph: `Followed by`. |
| `relation.incoming` | string | no | `Caused by` | Heading of the incoming list. Example for a battles graph: `Preceded by`. |

---

## Graph bundle

`crates/app/graphs/<graph-id>.json`, written by `cg bundle`. It is a serde serialization of `content-model`'s `Graph`, versioned by `bundle_version`:

```jsonc
{
  "bundle_version": 2,
  "id": "wwii-causes",
  "overview": { "title": "...", "thesis": "...", "root": "...", "watermark": true, "categories": {...}, "relation": {...}, "body_md": "..." },
  "timeline": true,                       // false = free mode
  "nodes": [
    {
      "id": "treaty-of-versailles",
      "title": "...", "kind": "major",
      "date": { "text": "1919-06-28", "start": -18450, "end": -18450, "precision": "day", "approximate": false },
                                          // start/end: days since 1970-01-01, proleptic Gregorian (see content-model)
      "color": "#b03a2e", "category": "political",
      "position": { "x": null, "y": 4 },
      "sources": ["..."],
      "body_md": "...",                   // raw Markdown, rendered when the node is opened
      "source_path": "nodes/treaty-of-versailles.md",
      "front_matter_raw": "title: ...\n", // the header block, for layout write-back
      "source_head": "---\n",              // the file before it…
      "source_tail": "---\n\nThe Treaty..." // …and after it, byte for byte, so the three rebuild the file
    }
  ],
  "edges": [ { "source": "treaty-of-versailles", "target": "weimar-hyperinflation", "label": "...", "strength": "strong" } ]
}
```

Image paths in `body_md` are rewritten to `graphs/<graph-id>/<path in the graph folder>`, URL-encoded: `graphs/<graph-id>/images/...` for the usual `images/` folder. Only images that a body refers to are copied, to `crates/app/graphs/<graph-id>/` at the same path.

`crates/app/graphs/index.json`: `{ "graphs": [ { "id", "title", "hidden" } ] }`. `hidden` is true for `_`-prefixed graphs.

## Saved layout (localStorage)

Key `cg:layout:<graph-id>`:

```json
{ "version": 1, "anchors": { "treaty-of-versailles": { "y": 6 }, "league-of-nations": { "x": 12, "y": 3 } } }
```

Only nodes whose anchor differs from the one the graph opened with are stored: those the reader dragged, and those a drop displaced. A dated node in timeline mode has only `y`. Entries for ids no longer in the graph are ignored. **Reset layout** deletes the key.

## Layout download

`<graph-id>-layout.zip`, made by **Download layout** ([persistence](features/persistence.md)):

```
nodes/<file>.md      # only files that don't already say their node's place; only the position line differs
layout.json          # same shape as the localStorage value, listing the same nodes, for `cg apply-layout`
```

The zip **freezes** the layout: it covers every node whose anchor differs from its file, including auto-placed and settle-moved nodes, not only what was dragged. (localStorage holds only what differs from the opened layout.)

Authors upload the `nodes/` files through GitHub's "Add file → Upload files", into the graph's `nodes/` folder, which replaces the old versions.
