# Decisions

Settled design decisions, one row each. Run `/resolve docs/decisions.md` to work through the open questions below.

## Decisions

Settled on 2026-12-08. Change them here if the plan changes, and update the feature docs they point to.

| Topic | Decision |
| --- | --- |
| Audience | Students making graded projects, professors grading them, and teachers assigning asynchronous homework ([vision](vision.md)) |
| Authors | Non-programmers. They publish through GitHub Pages; other hosting much later. |
| Scope | M0–M6 for one specific assignment; development continues afterwards |
| Assignment shape | Topic unknown. Target about 20 major and 30 minor nodes, dated and causal, with a paragraph-length thesis and sources. |
| Root node | Optional `root` node. Events flow left to right, and no single endpoint is required. |
| Time axis | x = time, y = free. The timeline turns off (free mode) when no node has a date. |
| Time scale | Linear for now. A later `eras` option will be purely additive. |
| Date ranges | A faint whisker bar behind the node, `\|----[node]----\|`, with caps at the start and end. The node is centered on the range's midpoint. |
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
| Clicks in the overlay margin | Empty space closes the overlay; a node or arrow navigates |
| Arrow click on the canvas | Flies to frame both endpoint nodes |
| Viewer editing | Read-only |
| Sidebar contents | Thesis and essay, legend, filters, and a collapsible index |
| Sidebar on selection | Always shows the overview |
| Language | Rust is a hard requirement |
| Content loading | A build-time bundle (`cg bundle`) |
| Hosting | GitHub Pages, online only |
| Devices | Desktop only for now |
| Scale | 100–200 nodes, many of them minor; WebGL rendering |
| BCE in dates | A negative year means BCE (`-44` = 44 BCE, with no year 0), as historians write it. Stored internally as astronomical years ([content-model](features/content-model.md)). |

## Open questions

- **R1. Overlapping whiskers:** two ranged events on the same row can have whiskers that cross, which makes it unclear which bar belongs to which node.
  - Should whiskers count for collisions, so that ranged events push each other onto separate rows? That is cleaner, but long events such as "WWI 1914–1918" would claim a whole row.
  - Or should only the box count?
  *Default: only the box counts; whiskers are faint enough to cross.*
- **R2. Approximate dates on the canvas:** should "c. 1890" look different from an exact date (for example dotted whisker caps, or a soft edge on the node), or only show "c." in the viewer's date label?
  *Default: label only.*
- **R3. Placement of ranged nodes:** a ranged node is centered on the **midpoint** of its range. For long events where the start matters most (a war *beginning*), should authors be able to choose `anchor: start` instead?
  *Default: midpoint always; no per-node option.*

## Notes

- 2026-12-08: Two rounds of questions were resolved in chat. The single-file plan was then split into these docs. The BCE convention was added during the split: authors write the years historians use, so an ISO-style astronomical year 0 would confuse them.
