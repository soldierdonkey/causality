# renderer

The `cg-renderer` crate. It draws a `Scene` (node boxes, whiskers, edges, titles, gridlines) with wgpu on its WebGL2 backend. It owns the camera (pan, zoom, fly-to) and picking (what is under the pointer). It knows nothing about Markdown or history; the [app](app-shell.md) builds the `Scene`.

## Files

- `crates/renderer/Cargo.toml`: wgpu 31 (`webgl` and `wgsl` features only), bytemuck; naga as a dev-dependency. glyphon and lyon arrive in M2.
- `crates/renderer/src/lib.rs`: `Renderer` (`new`, `resize`, `set_scene`, `render`), `RendererError`.
- `crates/renderer/src/scene.rs`: `Scene`, `SceneNode`, `NodeKind`, `Emphasis`, `Rect` (world-space rectangles and `Scene::bounds`).
- `crates/renderer/src/camera.rs`: `Camera { center, scale }`, `world_to_screen`, `screen_to_world`, `visible`, `pan_by`, `zoom_at`, `clamp_to`, `fit`; `SCALE_MIN`, `SCALE_MAX`. Planned for M5: `frame()` and the fly-to animation.
- `crates/renderer/src/nodes.rs`, `crates/renderer/src/shaders/nodes.wgsl`: node styles (`NodeStyle`, `style()`, shared with titles and whiskers) and instanced SDF rounded rectangles with border, glow and the pill morph (`NodeInstance`, `hex()`).
- `crates/renderer/tests/shaders.rs`: checks that every shader validates and translates to GLSL ES 3.0, as WebGL2 needs.
- `crates/renderer/src/whiskers.rs` (planned): instanced whisker lines and caps.
- `crates/renderer/src/edges.rs`, `crates/renderer/src/shaders/edges.wgsl` (planned): Bézier tessellation, dashes, arrowheads.
- `crates/renderer/src/text.rs` (planned): the `TextRenderer` trait and its glyphon implementation.
- `crates/renderer/src/pick.rs` (planned): spatial grid; hit-tests nodes and edges.
- `crates/renderer/src/lod.rs` (planned): zoom thresholds.
- `crates/renderer/fonts/` (planned): the bundled font. Its license goes in `THIRD_PARTY_NOTICES.md`.

## How it works

**Draw order:**
1. Time gridlines (timeline mode).
2. Whiskers.
3. Edges and arrowheads.
4. Node boxes.
5. Node titles.

Hover labels and tooltips are DOM, positioned by the app using `Camera::world_to_screen` ([app-shell](app-shell.md)).

**Scene.** The app builds a `Scene` (background, nodes with center, size, category color, title, kind and root flag) and hands it to `set_scene` when it changes. `set_scene` turns each `SceneNode` into styled instances and uploads them; `render(&camera)` only draws. A later node in `Scene.nodes` is drawn on top.

**Nodes.** `nodes::style()` turns a `SceneNode`'s kind, `root`, `greyed` and `emphasis` into a `NodeStyle` (fill, border, title color, opacity, border width, glow); titles and whiskers use the same style. Every node is one `NodeInstance` (center, size, fill, border, glow color, pill color, and `shape` = radius, border width, glow width in CSS px, minor flag) in a single draw call. The vertex shader builds a quad from `vertex_index`, padded by 2 CSS px plus the glow so nothing is clipped. The fragment shader computes the rounded rectangle's signed distance, which gives fill, border, glow and anti-aliasing (`fwidth`, so edges stay one device pixel wide at any zoom and pixel ratio). Output is premultiplied alpha.

| Style | Look |
| --- | --- |
| major | Filled with the category color, border 30% darker; title bold, white or near-black by the fill's luminance |
| minor | Fill 85% white, border in the category color; title in regular weight, near-black |
| root | 3.5-unit border and a 12 px glow |
| greyed (by a filter) | Colors 80% desaturated, 30% opacity (`GREY_OPACITY`). Still hoverable and clickable. |
| hovered | Darker, thicker border and a 10 px glow |
| dimmed (another node is hovered, and this one isn't a direct neighbour) | 25% opacity (`DIM_OPACITY`) |

Titles wrap to two lines and end with "…" if longer. The full title is in a DOM tooltip on hover.

**Whiskers.** A thin line at the node's vertical center, from start x to end x, with short vertical caps at both ends: `|----[Battle of the Bulge]----|`.
- It is drawn in the node's category color at low opacity.
- If the range is narrower than the box, the whisker is hidden behind it.
- It greys out with its node, and stays visible when minor nodes fade to pills.

**Edges.**
- Each edge is a quadratic Bézier, bent slightly so that A→B and B→A don't overlap.
- It is trimmed to the target box's border, where the arrowhead sits.
- Each curve is tessellated (`lyon`) into a strip. The strip is rebuilt only when nodes move.
- `strength` sets the style: weak is thin and dashed (the dash is computed in the shader from the length along the curve), moderate is normal, strong is thick.
- Edges are highlighted on hover, and greyed when either end is greyed.

**Level of detail.** Below a zoom threshold, minor nodes fade to plain colored pills without titles, and their edges thin out. They never disappear. Major titles are always drawn.

**Camera.**
- `Camera { center, scale }`: `center` is the world point in the middle of the canvas, `scale` is CSS pixels per world unit.
- `pan_by(delta)` moves the view with the pointer. `zoom_at(anchor, factor, viewport)` keeps the world point under the cursor fixed, with the scale clamped to `SCALE_MIN`–`SCALE_MAX` (0.2×–4×).
- `clamp_to(bounds)` keeps the center inside the graph's bounds, so the graph can't be scrolled out of sight.
- `Camera::fit(bounds, viewport, padding)` frames the whole graph. `frame(a, b)` frames two nodes (M5, used for [arrow clicks](navigation.md)).
- **Fly-to** is a smooth zoom-and-pan in the van Wijk–Nuij style (zoom out, pan, zoom in). It lasts about 500–700 ms, longer for longer distances. With reduced motion it becomes a 150 ms crossfade-like jump.

**Picking.** `pick(screen_point) -> Option<Hit::Node(i) | Hit::Edge(i)>`. Node rectangles and sampled edge curves are stored in a spatial grid. An edge is hit if the point is within 7 px of the curve (a 14 px band).

**Setup.** `Renderer::new(target, width, height, pixel_ratio)` takes any `wgpu::SurfaceTarget`; the app passes `SurfaceTarget::Canvas`. It asks for the GL backend only (WebGL2) with `Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits())`, because the default 2048 px texture limit is smaller than a full-window canvas on a high-DPI screen. Sizes passed to `new` and `resize` are physical pixels; the shader works in CSS pixels (physical ÷ `pixel_ratio`).

**Colors.** Colors are sRGB 0–1, as in CSS (`hex(0xb03a2e, 1.0)`). The renderer picks a non-sRGB surface format so colors and blending match the DOM exactly.

**Redraw.** `render()` runs only when the app marks the frame dirty ([app-shell](app-shell.md#how-it-works)). On `webglcontextlost` / `webglcontextrestored`, all GPU resources are rebuilt.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `SCALE_MIN` / `SCALE_MAX` | `camera.rs` | 0.2 / 4.0 | Zoom limits |
| `FLY_MS` | `camera.rs` | 500–700, by distance | Fly-to duration |
| `EDGE_HIT_PX` | `pick.rs` | 14 | Width of the clickable band around an edge |
| `EDGE_BEND` | `edges.rs` | tune | Curve bend |
| `LOD_MINOR_SCALE` | `lod.rs` | tune | Zoom below which minor nodes become pills |
| `GREY_OPACITY` | `nodes.rs` | 0.3 | Opacity of greyed items |
| `DIM_OPACITY` | `nodes.rs` | 0.25 | Opacity of items dimmed by hovering another node |
| `ROOT_GLOW` / `HOVER_GLOW` | `nodes.rs` | 12 px, 0.35 / 10 px, 0.3 | Glow width and opacity |

## Tests

- Native unit tests: camera round-trips, panning, cursor-anchored zoom at and beyond the limits, `clamp_to`, `fit`, the `NodeInstance` stride against its vertex attributes, node styles for each kind and state, the `Globals` uniform size (std140), `hex()`.
- `tests/shaders.rs`: every WGSL shader parses, validates, and translates to GLSL ES 3.0 with naga, so shader errors show up in `cargo test` instead of in the browser.
- Camera math for `frame` (M5). Native.
- Picking near curves, at arrowheads, and where nodes overlap edges. Also native.
- Performance: `content/_stress/` at 60 fps on a typical laptop; record the figure in Changes.
- By hand: text sharpness at every zoom level, and how the level-of-detail transitions look.

## Changes

- 2026-12-08: Node styles: major, minor, root (thicker border and glow), greyed, hovered and dimmed, computed in `nodes::style()`; the shader draws the glow and is ready for the pill morph ([M2](../todo/renderer-m2-draw-graph.md)).
- 2026-12-08: wgpu 31 on WebGL2 clears the canvas and draws `Scene.nodes` as instanced SDF rounded rectangles. Checked by hand in headless Chrome (SwiftShader) at 1× and 2× pixel ratio: one sharp box, centered. Release WASM is 1.8 MB before compression. No stress graph yet, so no fps figure ([M0](../roadmap.md)).
- 2026-12-08: Planned. Not yet built ([M2](../todo/renderer-m2-draw-graph.md)).

## Gotchas

- **Text** is the main risk: glyphon and wgpu must use matching versions, and text quality on WebGL varies. Keep text behind the `TextRenderer` trait. The fallback draws titles with Canvas2D into a texture atlas, at 1×, 2× and 4×.
- **WASM size:** wgpu adds about 1–2 MB. Use `wasm-opt -Oz` and compression on the server, and show a loading screen.
- The bundled font must have a license that allows redistribution (for example the OFL). Record it in `THIRD_PARTY_NOTICES.md`.
