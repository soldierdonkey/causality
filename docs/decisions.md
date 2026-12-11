# Decisions

Settled design decisions, one row each. Run `/resolve docs/decisions.md` to work through the open questions below.

## Decisions

Settled on 2026-12-08. Change them here if the plan changes, and update the feature docs they point to.

| Topic | Decision |
| --- | --- |
| Audience | Students making graded projects, professors grading them, and teachers assigning asynchronous homework ([vision](vision.md)) |
| Authors | Non-programmers. They publish through GitHub Pages; other hosting much later. |
| Scope | M0–M6 for one specific assignment; development continues afterwards |
| Assignment shape | The causes of the American Civil War: 15 major and 30 minor nodes, all dated and causal, with a paragraph-length thesis and the same two sources on every node. The node list is final. (Until the topic was known the target was about 20 major and 30 minor, and `content/assignment/` held a placeholder on the First World War.) |
| Root node | Optional `root` node. Events flow left to right, and no single endpoint is required. |
| Time axis | x = time, y = free. The timeline turns off (free mode) when no node has a date. |
| Time scale | Linear for now. A later `eras` option will be purely additive. |
| Date ranges | A faint whisker bar behind the node, `\|----[node]----\|`, with caps at the start and end. The node is centered on the range's midpoint. |
| Whiskers in collisions | Only the box counts; whiskers may cross (settled R1 in M3) |
| Dragging dated nodes | Locked to their date on x; they can only be dragged vertically |
| Guided tours | Deferred |
| Filters | Non-matching items are greyed out, not hidden. Filter state in the URL comes after M6. |
| Edge direction | `leads_to` and `caused_by` are both accepted, then merged |
| Edge types | A free-text label plus an optional `strength`; no fixed types yet |
| Relation wording | Optionally renamed per graph through `relation` in `overview.md` |
| Sources | An optional `sources` list, on nodes only |
| Node kinds | `major` / `minor`; categories cover the rest of the variety |
| Minor nodes when zoomed out | Fade to pills without titles; never hidden |
| Graph sharing | Graphs are self-contained |
| Media | Standard Markdown images |
| After a drag | Neighbors spring back, unless they would collide with the dropped node. Anchors snap to a fine invisible grid. |
| Who drags | Both authors and readers; there is no separate layout mode |
| Layout persistence | localStorage, plus write-back into the `.md` files |
| Node style | Uniform rounded rectangles with the title inside |
| Clicks in the overlay margin | A click on empty margin closes the overlay. The margins are plain background, with no map nodes or arrows to click ([viewer](features/viewer.md)). |
| Connections in the overlay | Arrow buttons in the side margins, one per connection (causes left, effects right), and the "Caused by" / "Led to" footer lists ([navigation](features/navigation.md)). |
| Overlay margins | Fixed 96 px at the sides and 32 px above and below, plain background; the panel and its text take the rest of the width. In a dated graph the time ruler stays visible on top and the panel starts 32 px below it. |
| Arrow click on the canvas | Flies to frame both endpoint nodes |
| Viewer editing | Read-only |
| Sidebar contents | Thesis and essay, legend, filters, and a collapsible index |
| Sidebar state | Open by default; the reader's collapse is remembered in localStorage (`cg.sidebar.open`) |
| Sidebar and canvas layout | The canvas fills the area beside the sidebar (a flex-like sibling, not an overlay), and the overlay covers that area. Collapsing resizes the canvas and shifts the camera so nodes keep their screen position ([sidebar](features/sidebar.md)). |
| Index order | Dated graph: dated nodes by date (a range by its start), then undated nodes alphabetically, ties by title. Free mode: alphabetical. |
| Index focus | Focusing an entry lights its node; a node that is off-screen is panned in the shortest way, without a change of zoom, and an on-screen one doesn't move the view. Closing the overlay returns focus to the index entry it was opened from, else to the canvas area. |
| Reset filters | One "Reset filters" button, shown only while a criterion differs from its default ([filters](features/filters.md)) |
| Routing | The URL hash is the source of truth: navigation actions only set it, and `hashchange` drives the overlay. A different graph reloads the page. With one listed graph, `#/` replaces itself with `#/<graph>` ([navigation](features/navigation.md)). |
| Sidebar on selection | Always shows the overview |
| Language | Rust is a hard requirement |
| Content loading | A build-time bundle (`cg bundle`) |
| Hosting | GitHub Pages, online only |
| Devices | Desktop only for now |
| Scale | 100–200 nodes, many of them minor; WebGL rendering |
| BCE in dates | A negative year means BCE (`-44` = 44 BCE, with no year 0), as historians write it. Stored internally as astronomical years ([content-model](features/content-model.md)). |
| Approximate dates | "c. 1890" shows "c." in the viewer's date label only. The canvas draws it like an exact date. |
| Ranged node placement | A ranged node is centered on the **midpoint** of its range, with a whisker from start to end. There is no per-node `anchor` option; add an optional field later if real content needs it. |

## Open questions

None.

## Notes

- 2026-12-08: Two rounds of questions were resolved in chat. The single-file plan was then split into these docs. The BCE convention was added during the split: authors write the years historians use, so an ISO-style astronomical year 0 would confuse them.
- 2026-12-08: Overlay margins: `/resolve` on the M4 todo ([roadmap](roadmap.md)) replaced "a node or arrow navigates" in the margin with plain-background margins and arrow buttons. Reason: the widest text box matters more than seeing the surroundings, and the footer lists keep the edge labels.
- 2026-12-11: R2 and R3 resolved while resolving general-m7-polish (finished 2026-12-11; see [accessibility](features/accessibility.md)). Both kept their defaults: the content has no approximate or start-anchored ranged node that needs more, and an optional field can be added later without breaking content.
