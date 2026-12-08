# Roadmap

Milestones in order. Each one is a todo, with its steps and "done when" criteria in its file. Progress is tracked in [TODO.md](TODO.md).

**M0–M6 are required for the assignment.**

| M | Todo | Goal |
| --- | --- | --- |
| **M0** | [general-m0-scaffold](todo/general-m0-scaffold.md) | Workspace, an app that draws one rectangle, deployment to Pages |
| **M1** | [content-model-m1-parse-and-validate](todo/content-model-m1-parse-and-validate.md) | Content format parsed and validated; `cg check`, `cg bundle`, `cg stress`; test graphs written |
| **M2** | [renderer-m2-draw-graph](todo/renderer-m2-draw-graph.md) | The graph drawn with WebGL: nodes, whiskers, arrows, camera, picking, time ruler; e2e harness |
| **M3** | [layout-m3-timeline-and-drag](todo/layout-m3-timeline-and-drag.md) | Timeline, grid, physics, dragging; localStorage and layout write-back |
| **M4** | [viewer-m4-overlay](todo/viewer-m4-overlay.md) | Markdown overlay with the zoom-in transition |
| **M5** | [navigation-m5-arrows-and-fly-to](todo/navigation-m5-arrows-and-fly-to.md) | Clickable arrows, in-overlay navigation, fly-to |
| **M6** | [sidebar-m6-sidebar-filters-routing](todo/sidebar-m6-sidebar-filters-routing.md) | Sidebar, filters, index, deep links; **assignment graph published** ✅ |
| M7 | [general-m7-polish](todo/general-m7-polish.md) | Accessibility, reduced motion, visual and performance polish |
| M8 | [publishing-m8-author-template](todo/publishing-m8-author-template.md) | Author guide, template repo, prebuilt releases |

## Later

Not scheduled. Move an item into a todo when it is picked up.

- Guided tours: author-defined sequences with Next and Prev.
- Filter state in deep links.
- An `eras` time scale that stretches or squeezes chosen periods. It must be additive: graphs without it stay linear.
- Phone and tablet support.
- Edge types, and sources on edges.
- Node size that varies with importance.
- Hosting other than GitHub Pages.
- Drag-a-folder-into-the-browser loading, so anyone can view their own graph without hosting.
