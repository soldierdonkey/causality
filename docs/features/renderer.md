# renderer

The `cg-renderer` crate. It draws a `Scene` (node boxes, whiskers, edges, titles, gridlines) with wgpu on its WebGL2 backend. It owns the camera (pan, zoom, fly-to) and picking (what is under the pointer). It knows nothing about Markdown or history; the [app](app-shell.md) builds the `Scene`.

## Files

- `crates/renderer/Cargo.toml`: wgpu 31 (`webgl` and `wgsl` features only), bytemuck; on `wasm32` only, web-sys, js-sys and wasm-bindgen for Canvas2D text; naga as a dev-dependency.
- `crates/renderer/src/lib.rs`: `Renderer` (`new`, `resize`, `set_scene`, `render(camera, gridlines)`, `title_truncated`), `RendererError`, the `Pipelines` helper.
- `crates/renderer/src/scene.rs`: `Scene`, `SceneNode`, `SceneWhisker`, `SceneEdge`, `Strength`, `NodeKind`, `Emphasis`, `Rect` (world-space rectangles and `Scene::bounds`).
- `crates/renderer/src/camera.rs`: `Camera { center, scale }`, `world_to_screen`, `screen_to_world`, `visible`, `pan_by`, `zoom_at`, `clamp_to`, `fit`, `frame`; `Flight` (the fly-to path); `SCALE_MIN`, `SCALE_MAX`, `FRAME_SCALE_MAX`, `FLY_MS`, `OVERLAY_FLY_MS`.
- `crates/renderer/src/nodes.rs`, `crates/renderer/src/shaders/nodes.wgsl`: node styles (`NodeStyle`, `style()`, shared with titles and whiskers) and instanced SDF rounded rectangles with border, glow and the pill morph (`NodeInstance`, `hex()`).
- `crates/renderer/tests/shaders.rs`: checks that every shader validates and translates to GLSL ES 3.0, as WebGL2 needs.
- `crates/renderer/src/segments.rs`, `crates/renderer/src/shaders/segments.wgsl`: anti-aliased straight segments (`SegmentInstance`), width in CSS pixels: whiskers and their caps (`whiskers()`), and the time gridlines (`Gridline`, `gridlines()`).
- `crates/renderer/src/edges.rs`, `crates/renderer/src/shaders/edges.wgsl`: `Curve`, `EdgePath` and `edge_path` (trimmed, sampled curves, shared with picking), `tessellate` (hand-rolled strips and arrowheads), dashes and widths in the shader.
- `crates/renderer/src/text.rs`: the `TextRenderer` trait with `Canvas2dText` (wasm32) and `StubText` (native); `layout_title` (two-line wrapping with "…"); the glyph `Atlas` (shelf packing, levels, `mipmaps`); `GlyphInstance` quads.
- `crates/renderer/src/shaders/common.wgsl`: `Globals` and helpers, prepended to every shader by `Pipelines::build`.
- `crates/renderer/src/shaders/text.wgsl`: glyph quads sampling the atlas.
- `crates/renderer/src/pick.rs`: `Picker` (a uniform spatial grid over node rectangles and edge-path segments), `Hit`, `EDGE_HIT_PX`.
- `crates/renderer/src/lod.rs`: `LOD_MINOR_SCALE`, `LOD_BAND`, `pill_amount(scale)`, `is_pill(scale)`.

## How it works

**Draw order:**
1. Time gridlines (timeline mode).
2. Whiskers.
3. Edges and arrowheads.
4. Node boxes.
5. Node titles.

Every pipeline shares the `Globals` uniform (viewport, camera, `pill`, pixel ratio, text level) from `common.wgsl` and premultiplied-alpha blending; `Pipelines::build` prepends `common.wgsl` to each shader.

Hover lighting is chosen by the app (`Emphasis` on each node and edge) and drawn here; tooltips are DOM, positioned at the pointer by the app ([app-shell](app-shell.md#how-it-works)).

**Scene.** The app builds a `Scene` (background, nodes with center, size, category color, title, kind and root flag; sizes are the [layout](layout.md) footprint inset by `NODE_INSET`, 152×48) and hands it to `set_scene` when it changes. `set_scene` turns each `SceneNode` into styled instances and uploads them; `render(&camera)` only draws. A later node in `Scene.nodes` is drawn on top.

**Nodes.** `nodes::style()` turns a `SceneNode`'s kind, `root`, `greyed` and `emphasis` into a `NodeStyle` (fill, border, title color, opacity, border width, glow); titles and whiskers use the same style. Every node is one `NodeInstance` (center, size, fill, border, glow color, pill color, and `shape` = radius, border width, glow width in CSS px, minor flag) in a single draw call. The vertex shader builds a quad from `vertex_index`, padded by 2 CSS px plus the glow so nothing is clipped. The fragment shader computes the rounded rectangle's signed distance, which gives fill, border, glow and anti-aliasing (`fwidth`, so edges stay one device pixel wide at any zoom and pixel ratio). Output is premultiplied alpha.

| Style | Look |
| --- | --- |
| major | Filled with the category color, border 30% darker; title bold, white if that has 4.5:1 contrast on the fill, else near-black (`TITLE_DARK`, which then always has it) |
| minor | Fill 85% white, border in the category color; title in regular weight, near-black |
| root | 3.5-unit border and a 12 px glow |
| greyed (by a filter) | Colors 80% desaturated, 30% opacity (`GREY_OPACITY`). Still hoverable and clickable. |
| hovered | Darker, thicker border and a 10 px glow |
| dimmed (another node is hovered, and this one isn't a direct neighbour) | 25% opacity (`DIM_OPACITY`) |

Titles wrap to two lines and end with "…" if longer. The full title is in a DOM tooltip on hover.

**Text.** Titles are drawn from a glyph atlas that the browser rasterizes:
- `TextRenderer` is the platform's text engine: `measure(text, weight, px)` and `draw_atlas(width, height, draws)`. `Canvas2dText` uses an offscreen Canvas2D (`willReadFrequently`) with the app's `font-family`, so titles look like the DOM text. `StubText` (half an em per character, empty bitmap) keeps native builds and tests working.
- `layout_title` wraps a title to at most two lines within the box width minus `TITLE_PAD_X` on each side, breaking between words (or inside a word that alone is too long). If the rest doesn't fit on line two, it is cut and ends with "…", and the layout is marked `truncated` (the app's tooltip reads `Renderer::title_truncated`). Pen positions are measured prefixes (`measureText` of the line up to each glyph), so kerning is kept. Major titles are bold, minor regular. Layouts are cached by (title, weight).
- The `Atlas` holds every (glyph, weight) used by the scene at 1×, 2× and 4× of `TITLE_SIZE` pixels, shelf-packed into one 2048-wide R8 texture with 8 px of padding per glyph and 4 CPU box-filtered mip levels. If it would be taller than the device allows, the largest levels are dropped. It is rebuilt only when a new glyph appears.
- Each frame picks the smallest level at least as large as the text on screen (`scale × pixel_ratio`); glyph quads are rebuilt only when that level changes. When one atlas pixel maps to one device pixel, `text.wgsl` snaps each glyph to the pixel grid, so it is drawn exactly as Canvas2D rasterized it.
- The font is Source Sans 3, self-hosted by the app (`crates/app/fonts/`, [app-shell](app-shell.md)). The app awaits `document.fonts.load` for both weights before the renderer builds the atlas.

**Gridlines.** `render` takes the app's `Gridline`s (world x, width, color) each frame and draws each as a vertical segment across the visible area, first, under everything else. The app makes one per ruler tick ([app-shell](app-shell.md#how-it-works)).

**Whiskers.** A thin line at the node's vertical center, from start x to end x, with short vertical caps at both ends: `|----[Battle of the Bulge]----|`.
- The app passes one `SceneWhisker { node, x0, x1 }` per ranged node (from `LayoutState::whiskers`); `segments::whiskers` turns it into three segments, 1.5 CSS px wide, with 20-unit caps (shorter than the 56-unit box).
- It is drawn in the node's category color at `WHISKER_ALPHA` (0.55), times the node's opacity.
- If the range is narrower than the box, the whisker is hidden behind it.
- It greys out with its node, and stays visible when minor nodes fade to pills.

**Edges.** The app passes one `SceneEdge { source, target, strength, greyed, emphasis }` per edge.
- Each edge is a quadratic Bézier between the two box centers (`Curve::between`), its control point pushed `EDGE_BEND` (15%) of the distance to the right of the direction of travel (at most 120 units), so A→B and B→A bend to opposite sides.
- `edge_path` trims it where it leaves the cause's box and `TIP_GAP` (2 units) before the effect's box (a 64-step scan, then bisection), and samples the visible part every ~20 world units (8–32 samples) with normals and arc length. If the boxes overlap so nothing is visible, there is no edge. Picking uses the same `EdgePath`.
- `tessellate` hand-rolls a triangle strip per path: each sample gives two vertices, (world point, normal, side). The shader pushes them apart by the width in CSS pixels, plus a pixel for anti-aliasing, so the strip is rebuilt only when the scene changes, never on zoom. The strip stops under the arrowhead.
- The arrowhead is a triangle at the tip in CSS pixels, anti-aliased with barycentric coordinates.
- `strength` sets the style: weak is 1.25 px and dashed (6 px on, 4 off, from the arc length × scale in the shader), moderate 1.75 px, strong 3 px, with matching arrowheads.
- Edges are a neutral dark grey. Lit edges (hover) are darker and 1.4× wider; dimmed ones fade to `DIM_OPACITY`; an edge is greyed when it or either end is greyed.

**Level of detail.** Zoomed out, minor nodes fade to plain colored pills without titles, and their edges thin out. They never disappear. Major titles are always drawn.
- `lod::pill_amount(scale)` is 0 above `LOD_MINOR_SCALE + LOD_BAND` (0.48), 1 below `LOD_MINOR_SCALE - LOD_BAND` (0.32), and a smoothstep in between. It depends only on the zoom, so there is no timer and no extra frame: `render` writes it to `Globals.pill` every frame.
- `nodes.wgsl` mixes a minor node's fill and border toward its category color (`NodeInstance.pill`) and its corner radius toward half its height; `text.wgsl` fades minor titles by the same amount; `edges.wgsl` thins edges touching a minor node toward `LOD_THIN` (0.6) of their width.
- The first view (no smaller than 0.5×) is always above the band.

**Camera.**
- `Camera { center, scale }`: `center` is the world point in the middle of the canvas, `scale` is CSS pixels per world unit.
- `pan_by(delta)` moves the view with the pointer. `zoom_at(anchor, factor, viewport)` keeps the world point under the cursor fixed, with the scale clamped to `SCALE_MIN`–`SCALE_MAX` (0.2×–4×).
- `clamp_to(bounds)` keeps the center inside the graph's bounds, so the graph can't be scrolled out of sight.
- `Camera::fit(bounds, viewport, padding)` frames the whole graph. `Camera::frame(a, b, viewport, padding)` is `fit` of two rectangles, never zoomed in past `FRAME_SCALE_MAX` (1.5), so two close nodes aren't blown up (used for [arrow clicks](navigation.md)).
- **Fly-to** is `Flight::new(from, to, viewport_width)`: a smooth zoom-and-pan along the path of van Wijk and Nuij's "Smooth and efficient zooming and panning" (ρ = √2): the view zooms out while it pans, then in. `at(t)` gives the camera at `t` (0 to 1) of the way, easing in and out (smoothstep), exact at both ends, with the scale kept within `SCALE_MIN`–`SCALE_MAX`. A move with no pan is a pure zoom at a constant factor per step. `duration_ms()` is 500 ms for a short flight up to 700 ms for a long one (path length 2 and over); the caller may cap it, as the [overlay](navigation.md) does with `OVERLAY_FLY_MS` (400). The renderer only supplies the math; the app's frames drive it (`canvas::fly_to`). With reduced motion the app jumps to the end instead.

**Picking.** `Picker::new(&scene)` puts every node rectangle and every segment of every `EdgePath` (the same sampled curves that are drawn) into a grid of 256-unit cells; segments are inserted with the widest band they can have (at `SCALE_MIN`). `pick(world_point, scale) -> Option<Hit>` looks only at the point's cell: a node whose box contains the point wins (the last one drawn, if several), else the nearest edge within 7 CSS px of its curve (a 14 px band, `EDGE_HIT_PX`), which includes the arrowhead. The app converts the pointer with `Camera::screen_to_world` and rebuilds the picker only when positions change.

**Setup.** `Renderer::new(target, width, height, pixel_ratio)` takes any `wgpu::SurfaceTarget`; the app passes `SurfaceTarget::Canvas`. It asks for the GL backend only (WebGL2) with `Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits())`, because the default 2048 px texture limit is smaller than a full-window canvas on a high-DPI screen. Sizes passed to `new` and `resize` are physical pixels; the shader works in CSS pixels (physical ÷ `pixel_ratio`).

**Colors.** Colors are sRGB 0–1, as in CSS (`hex(0xb03a2e, 1.0)`). The renderer picks a non-sRGB surface format so colors and blending match the DOM exactly.

**Redraw.** `render()` runs only when the app marks the frame dirty ([app-shell](app-shell.md#how-it-works)). On `webglcontextrestored` the app builds a new `Renderer` and calls `set_scene`, which rebuilds every GPU resource, the glyph atlas included.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `SCALE_MIN` / `SCALE_MAX` | `camera.rs` | 0.2 / 4.0 | Zoom limits |
| `FLY_MS` | `camera.rs` | 500–700, by distance | Fly-to duration |
| `OVERLAY_FLY_MS` | `camera.rs` | 400 | The longest a fly-to takes while the overlay is open |
| `FRAME_SCALE_MAX` | `camera.rs` | 1.5 | `Camera::frame` never zooms in past this |
| `WHISKER_WIDTH_PX` / `WHISKER_CAP` / `WHISKER_ALPHA` | `segments.rs` | 1.5 px / 20 units / 0.55 | Whisker line width, cap height, opacity |
| `EDGE_HIT_PX` | `pick.rs` | 14 | Width of the clickable band around an edge |
| `EDGE_BEND` | `edges.rs` | 0.15 (max 120 units) | Curve bend, as a fraction of the distance |
| `LOD_THIN` | `edges.wgsl` | 0.6 | Width of edges touching a minor node once it is a pill |
| `LOD_MINOR_SCALE` / `LOD_BAND` | `lod.rs` | 0.4 / 0.08 | Zoom at which minor nodes are halfway to pills, and half the fade band |
| `GREY_OPACITY` | `nodes.rs` | 0.3 | Opacity of greyed items |
| `DIM_OPACITY` | `nodes.rs` | 0.25 | Opacity of items dimmed by hovering another node |
| `ROOT_GLOW` / `HOVER_GLOW` | `nodes.rs` | 12 px, 0.35 / 10 px, 0.3 | Glow width and opacity |

## Tests

- Native unit tests: camera round-trips, panning, cursor-anchored zoom at and beyond the limits, `clamp_to`, `fit`, the `NodeInstance` stride against its vertex attributes, node styles for each kind and state, the `Globals` uniform size (std140), `hex()`.
- Level of detail (unit): `pill_amount` is 0 above the band, 1 below, ½ at `LOD_MINOR_SCALE`, and never decreases as the scale falls.
- Edges (unit): trimming at both borders, arc length, reverse edges bending to opposite sides, overlapping boxes giving no edge, strip and arrowhead vertex counts and strength styles.
- Whiskers (unit): a line and two caps at the node's height, greyed with the node; `Scene::bounds` includes them.
- Text (unit, with `StubText`): one-line titles and pen positions, wrapping between words, "…" on the second line, a word too long for a line, non-ASCII titles; atlas packing without overlaps, level choice, dropping levels when too tall; mip averaging; glyph quads centered in the box at every level.
- `tests/shaders.rs`: every WGSL shader (with `common.wgsl` prepended) parses, validates, and translates to GLSL ES 3.0 with naga, so shader errors show up in `cargo test` instead of in the browser.
- `Camera::frame` shows both rectangles within the padding and is capped at `FRAME_SCALE_MAX`; `Flight` starts and ends on its cameras, zooms out on a long pan, moves the center only forward, zooms at a constant factor when there is no pan, keeps the scale within limits, and takes longer for longer flights. Native.
- Picking (unit): inside boxes, the edge band at two scales, reverse edges, arrowheads, nodes over edges and over each other.
- Performance: `content/_stress/` at 60 fps on a typical laptop, read from the `?debug` readout while panning; record the figure and the machine in Changes.
- e2e ([testing](testing.md)): every node and edge drawn, hover lighting, tooltips, context loss.
- By hand: text sharpness at every zoom level, and how the level-of-detail transitions look.

## Changes

- 2026-12-11: Visual tuning for [M7](../roadmap.md): the user signed off on screenshots of `assignment` (fit and zoomed) and `_stress` as they are, so edge bend, level-of-detail thresholds, whisker opacity and typography are unchanged.
- 2026-12-11: The WASM budget is now 2.6 MB before compression after `wasm-opt -Oz` (was 1.5 MB). The release build is 2.5 MB, so it is within budget; `wgpu` on WebGL2 is about 1 MB of it. Replacing `wgpu` would be the way to go lower ([M7](../roadmap.md)).
- 2026-12-11: Measured for [M7](../roadmap.md): `render()` on `_stress` (200 nodes) averages 2.2 ms with the whole graph in view (scale 0.5) and 0.3 ms zoomed in, from the `?debug` readout while panning, in headless Chromium on SwiftShader (software GL, so the 25 fps it reads is the rasterizer, not the app); the budget is 4 ms. 60 fps on a real GPU is **not** confirmed. The release WASM is 2.5 MB after `wasm-opt -Oz` (1.0 MB gzipped), over the then-budget of 1.5 MB: `naga` 0.58 MB, `wgpu_core` 0.35 MB, `wgpu_hal` 0.07 MB, `core` 0.28 MB, `tachys`/`reactive_graph` (leptos) 0.18 MB, `pulldown_cmark` 0.07 MB, measured with `twiggy` on the unoptimized build. `panic = "abort"` saved nothing (2,528,513 → 2,528,299 bytes), so it was not kept.
- 2026-12-11: A major node's title is white when white has 4.5:1 contrast on the fill (WCAG 2.2 AA), else near-black; `TITLE_DARK` is darker (`#050508`, was `#1f2126`). The old rule switched at luminance 0.45, so mid-tone fills such as `#2e86c1` and `#b9770e` got 3.7–4.0:1. Checked: a unit test over a grid of fills, for major and minor nodes ([M7](../roadmap.md)).
- 2026-12-08: `Camera::frame` and `Flight` (the van Wijk–Nuij fly-to) added, with native tests ([M5](../roadmap.md), [navigation](navigation.md)). 60 fps check: on `_stress` (1440×900 CSS px) in headless Chromium with ANGLE Metal on an Apple M3 MacBook, a fly-to ran 33 frames in 538 ms (**61 fps**) and `render` took 0.4–0.6 ms. No per-frame rendering code changed.

- 2026-12-08: With dragging, the scene is uploaded again every frame the layout moves. 60 fps check in [layout](layout.md#changes): 59–60 fps on `_stress` while dragging ([M3](../roadmap.md)).
- 2026-12-08: 60 fps check: `_stress` (200 nodes, 1440×900 CSS px at 2× pixel ratio) panned continuously for 4 s at 0.2× and zoomed in reads **60 fps, 0.7 ms per `render`** on an Apple M3 MacBook (headless Chromium, ANGLE Metal; 241 frames in 4.0 s) ([M2](../roadmap.md)).
- 2026-12-08: Time gridlines: `render` draws the app's gridlines under the scene with the segment pass ([M2](../roadmap.md)).
- 2026-12-08: Level of detail: below about 0.4× minor nodes fade into pills (no title, category fill) and their edges thin, all driven by the zoom in the shaders. Checked by zooming out on `_stress` with Playwright in headless Chromium ([M2](../roadmap.md)).
- 2026-12-08: Picking: `Picker` hit-tests nodes and edges (14 px band) through a spatial grid, with native tests ([M2](../roadmap.md)).
- 2026-12-08: Edges: quadratic Béziers trimmed at both boxes, hand-rolled strips with arc length (no lyon), arrowheads, and weak (dashed), moderate and strong styles. Checked by eye in headless Chrome at 1× and 2× ([M2](../roadmap.md)).
- 2026-12-08: Whiskers: a segment pass draws `|----|` behind ranged nodes in the node's color. Checked by eye on `_stress` in headless Chrome ([M2](../roadmap.md)).
- 2026-12-08: Titles: a Canvas2D glyph atlas (1×, 2×, 4×, mipmapped) behind `TextRenderer`, two-line wrapping with "…", bold for major and regular for minor nodes, in self-hosted Source Sans 3. Checked by eye in headless Chrome at 1× and 2× pixel ratio: sharp, wrapped, accented letters and „quotes“ correct ([M2](../roadmap.md)).
- 2026-12-08: Node styles: major, minor, root (thicker border and glow), greyed, hovered and dimmed, computed in `nodes::style()`; the shader draws the glow and is ready for the pill morph ([M2](../roadmap.md)).
- 2026-12-08: wgpu 31 on WebGL2 clears the canvas and draws `Scene.nodes` as instanced SDF rounded rectangles. Checked by hand in headless Chrome (SwiftShader) at 1× and 2× pixel ratio: one sharp box, centered. Release WASM is 1.8 MB before compression. No stress graph yet, so no fps figure ([M0](../roadmap.md)).
- 2026-12-08: Planned. Not yet built ([M2](../roadmap.md)).

## Gotchas

- **Text** stays behind the `TextRenderer` trait. glyphon was ruled out (it needs wgpu 30); an MSDF atlas could replace Canvas2D later behind the same trait. Above 4× (scale 4 on a 2× screen is 8 device px per unit) the 4× level is magnified and slightly soft.
- The atlas is a per-glyph atlas, so ligatures and complex scripts (Arabic shaping, Indic clusters) are not shaped; titles in those scripts would need a per-title atlas.
- **WASM size:** wgpu adds about 1–2 MB; the budget is 2.6 MB (the release build is 2.5 MB). Use `wasm-opt -Oz` and compression on the server, and show a loading screen.
- The font's license (SIL OFL 1.1) is in `THIRD_PARTY_NOTICES.md`; keep it there if the font files change.
