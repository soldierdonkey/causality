# renderer

The `cg-renderer` crate. It draws a `Scene` (node boxes, whiskers, edges, titles, gridlines) with wgpu on its WebGL2 backend. It owns the camera (pan, zoom, fly-to) and picking (what is under the pointer). It knows nothing about Markdown or history; the [app](app-shell.md) builds the `Scene`.

## Files

- `crates/renderer/Cargo.toml` (planned): wgpu (`webgl` feature), glyphon, lyon, glam.
- `crates/renderer/src/lib.rs` (planned): `Renderer`, `Scene`, the style types, `render()`.
- `crates/renderer/src/camera.rs` (planned): `Camera { center, scale }`, world↔screen conversion, clamping, `fit()`, `frame()`, fly-to animation.
- `crates/renderer/src/nodes.rs`, `crates/renderer/src/shaders/nodes.wgsl` (planned): instanced SDF rounded rectangles.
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

**Nodes.** Every node is one instance (position, size, fill, border, flags) in a single draw call. The fragment shader computes the rounded rectangle's signed distance, which gives fill, border and anti-aliasing.

| Style | Look |
| --- | --- |
| major | Filled with the category color; title bold, in a contrasting color |
| minor | Pale fill, colored border, title in regular weight |
| root | Thicker outline and a subtle glow |
| greyed (by a filter) | Desaturated, about 30% opacity. Still hoverable and clickable. |
| hovered / focused | Highlighted; every other node not linked to it is dimmed |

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
- `Camera { center, scale }`, with the scale clamped to about 0.2×–4×.
- Wheel and pinch zoom are anchored at the cursor.
- `fit(bounds)` frames the whole graph, and `frame(a, b)` frames two nodes (used for [arrow clicks](navigation.md)).
- **Fly-to** is a smooth zoom-and-pan in the van Wijk–Nuij style (zoom out, pan, zoom in). It lasts about 500–700 ms, longer for longer distances. With reduced motion it becomes a 150 ms crossfade-like jump.

**Picking.** `pick(screen_point) -> Option<Hit::Node(i) | Hit::Edge(i)>`. Node rectangles and sampled edge curves are stored in a spatial grid. An edge is hit if the point is within 7 px of the curve (a 14 px band).

**Redraw.** `render()` runs only when the app marks the frame dirty ([app-shell](app-shell.md#how-it-works)). On `webglcontextlost` / `webglcontextrestored`, all GPU resources are rebuilt.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `SCALE_MIN` / `SCALE_MAX` | `camera.rs` | 0.2 / 4.0 | Zoom limits |
| `FLY_MS` | `camera.rs` | 500–700, by distance | Fly-to duration |
| `EDGE_HIT_PX` | `pick.rs` | 14 | Width of the clickable band around an edge |
| `EDGE_BEND` | `edges.rs` | tune | Curve bend |
| `LOD_MINOR_SCALE` | `lod.rs` | tune | Zoom below which minor nodes become pills |
| `GREY_OPACITY` | `nodes.wgsl` | 0.3 | Opacity of greyed items |

## Tests

- Camera math: world→screen→world round-trips, cursor-anchored zoom, and `fit` / `frame` bounds. These run natively.
- Picking near curves, at arrowheads, and where nodes overlap edges. Also native.
- Performance: `content/_stress/` at 60 fps on a typical laptop; record the figure in Changes.
- By hand: text sharpness at every zoom level, and how the level-of-detail transitions look.

## Changes

- 2026-12-08: Planned. Not yet built ([M2](../todo/renderer-m2-draw-graph.md)).

## Gotchas

- **Text** is the main risk: glyphon and wgpu must use matching versions, and text quality on WebGL varies. Keep text behind the `TextRenderer` trait. The fallback draws titles with Canvas2D into a texture atlas, at 1×, 2× and 4×.
- **WASM size:** wgpu adds about 1–2 MB. Use `wasm-opt -Oz` and compression on the server, and show a loading screen.
- The bundled font must have a license that allows redistribution (for example the OFL). Record it in `THIRD_PARTY_NOTICES.md`.
