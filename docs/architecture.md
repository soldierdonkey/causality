# Architecture

How the pieces fit. Each crate and app module has its own feature doc with the details. This page covers only the choices and the connections between the pieces.

## Technology choices

All logic is in Rust (a hard requirement, see [decisions](decisions.md)). HTML and CSS are used only for the page shell and its transitions.

| Concern | Choice | Why |
| --- | --- | --- |
| UI shell | **Leptos** (client-side rendering) | The sidebar, overlay, filters, tooltips and index are DOM, which gives good text, scrolling and accessibility |
| Graph rendering | **wgpu** with its **WebGL2** backend, drawing to a `<canvas>` behind the DOM | Draws 100–200+ nodes at 60 fps while the physics runs. Can switch to WebGPU later without a rewrite. |
| Node shapes | Instanced quads with an SDF rounded-rectangle shader; whiskers in an earlier instanced pass | Cheap at any node count and sharp at any zoom |
| Edges | Quadratic Béziers sampled and tessellated by hand into strips with arc length (for dashes), widened in CSS pixels in the shader; arrowhead triangles in the same buffer | Small, no dependency, and the geometry doesn't change with zoom |
| Text in the canvas | A **Canvas2D glyph atlas** (1×, 2×, 4×, mipmapped) sampled by a textured-quad pass, behind the `TextRenderer` trait; self-hosted Source Sans 3 | Browser font rendering that matches the DOM, and no wgpu version coupling (glyphon lagged behind wgpu 31). An MSDF atlas can replace it later behind the same trait ([renderer](features/renderer.md#how-it-works)). |
| Picking | A Rust spatial grid over node rectangles and sampled edge curves | WebGL has no built-in hit-testing |
| Layout and physics | A custom pure-Rust crate | Deterministic and unit-testable |
| Markdown | `pulldown-cmark`, plus a wiki-link pass | The standard parser |
| Front matter | **saphyr** 0.4 (YAML 1.2), read into a tree with line numbers ([content-model](features/content-model.md#gotchas)) | Matches Obsidian conventions; every diagnostic needs a line |
| Layout export | The `zip` crate (compiled to WASM) | Builds the "Download layout" file |
| Build | **Trunk** | The standard Leptos build tool |
| Hosting | **GitHub Pages** through GitHub Actions | Free, and authors need no setup |
| e2e tests | Playwright, in `e2e/` | The only non-Rust code; it tests the app but is not part of it |

## Crates

```
                ┌──────────────────── cli (bin `cg`)
                ▼
         content-model ◀──── layout ◀────┐
                ▲                        │
                └──────────────────── app (Leptos, wasm32) ────▶ renderer (wgpu)
```

| Crate | Package | Targets | Depends on | Doc |
| --- | --- | --- | --- | --- |
| `crates/content-model/` | `cg-content-model` | native + wasm | serde, saphyr, indexmap | [content-model](features/content-model.md) |
| `crates/layout/` | `cg-layout` | native + wasm | `cg-content-model` | [layout](features/layout.md) |
| `crates/renderer/` | `cg-renderer` | wasm (camera and picking math also native, for tests) | wgpu, bytemuck; web-sys on wasm (Canvas2D text) | [renderer](features/renderer.md) |
| `crates/cli/` | `cg` | native | `cg-content-model`, `cg-layout` | [cli](features/cli.md) |
| `crates/app/` | `cg-app` | wasm | all of the above except `cg`; leptos, pulldown-cmark, zip | [app-shell](features/app-shell.md) and the app feature docs |

Rules:
- `content-model` and `layout` have no web dependencies.
- `renderer` knows nothing about Markdown or history: it draws a `Scene` (rectangles, whiskers, curves, labels, styles) that `app` builds from the layout, the content model, and the filter state.

## Data flow

```
content/<graph>/*.md ──(cg check)──▶ errors / warnings (plain English, file + line)
                     ──(cg bundle)──▶ crates/app/graphs/<graph>.json
                                      crates/app/graphs/<graph>/images/*
                                      crates/app/graphs/index.json
                                               │  (Trunk copies graphs/ into dist/)
                                               ▼
   app: fetch index.json → fetch <graph>.json → content-model types
        → layout (anchors, physics) → app builds Scene → renderer draws
        → pointer events → picking → nav / drag / hover → state signals → redraw
```

Formats for every file in this flow are in [data-map.md](data-map.md). The render loop and app state are described in [app-shell](features/app-shell.md).
