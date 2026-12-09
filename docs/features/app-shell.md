# app-shell

The `cg-app` crate's frame. It mounts the Leptos app and holds the app state. It runs the render loop, routes pointer events between the canvas and the DOM, and draws the time ruler, tooltips and landing page. It also covers the workspace files. The overlay, navigation, sidebar, filters and persistence have their own docs.

## Files

- `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`: the workspace (edition 2024, shared `[workspace.dependencies]`, a size-optimized release profile), and the stable toolchain with the `wasm32-unknown-unknown` target.
- `crates/app/Cargo.toml`: leptos 0.8 (`csr`), `cg-content-model`, `cg-layout`, `cg-renderer`, wgpu (for `SurfaceTarget::Canvas`), web-sys, js-sys, wasm-bindgen, serde_json; the `test-hooks` feature ([testing](testing.md)). zip and flate2 are for the layout download ([persistence](persistence.md)); pulldown-cmark is for the [viewer](viewer.md)'s Markdown.
- `crates/app/index.html`: the Trunk entry point (`data-wasm-opt="z"` in release builds). `<link data-trunk rel="copy-dir" href="graphs">` copies the bundle into `dist/`; Trunk fails if the folder is missing, so run `cg bundle` first.
- `crates/app/style.css`: `@font-face` for Source Sans 3, page layout (full-window `.graph-canvas`, `.canvas-error`); later overlay and sidebar styles, transitions.
- `crates/app/fonts/`: Source Sans 3 regular and bold (`.otf.woff2`), copied to `dist/fonts/` by `<link data-trunk rel="copy-dir" href="fonts">`. License: `THIRD_PARTY_NOTICES.md`.
- `crates/app/src/main.rs`: mounts the app and the canvas, loads the graph, and shows a message if loading or the renderer fails.
- `crates/app/src/load.rs`: fetches `graphs/index.json` and the chosen `<graph>.json`, and checks `bundle_version`.
- `crates/app/src/scene.rs`: builds the renderer's `Scene` from the `Graph` and its `LayoutState` (colors, kinds, root, edges, whiskers); `apply_hover` (hover lighting); `edge_tooltip`; `BACKGROUND`.
- `crates/app/src/state.rs` (planned): `AppState`.
- `crates/app/src/canvas.rs`: `start` (which restores a saved layout and returns the canvas state for the buttons), renderer setup, sizing the canvas to the window and the device pixel ratio, `request_redraw()`, pointer events (drag, pan, zoom, hover through `Picker`, the arrow click), stepping the layout (`CanvasState::advance`), the fly-to (`fly_to`, `step_fly`), the pinned arrow (`pin_edge`), `initial_camera`, the tooltip timer.
- `crates/app/src/ruler.rs`: the `Ruler` component, `ticks()` (adaptive steps from millennia to months) and `gridlines()`.
- `crates/app/src/overlay.rs`, `crates/app/src/dive.rs`, `crates/app/src/panel.rs`, `crates/app/src/markdown.rs`: the node overlay ([viewer](viewer.md)); `canvas.rs` opens it on a click and gives it the canvas to move.
- `crates/app/src/tooltip.rs`: the `Tooltip` component (a DOM tooltip at the pointer), `PinnedLabel` (the label of a pinned arrow, [navigation](navigation.md)), `Tip`, `TOOLTIP_DELAY_MS`.
- `crates/app/src/nav.rs`: the navigation actions ([navigation](navigation.md)).
- `crates/app/src/landing.rs` (planned): the graph list at `#/`.
- `crates/app/graphs/` (generated, not tracked): output of `cg bundle`.

## How it works

**Loading.** On start, `load.rs` fetches `graphs/index.json` and reads the URL hash once: `#/<graph>` picks that graph; with no hash it takes the first graph that isn't hidden (the first of any if all are hidden). An unknown id, a failed fetch or a different `bundle_version` shows a message instead of the canvas. M6's router replaces the hash reading with the same URL shape. The canvas waits for both weights of the font (`document.fonts.load`, `FONT_FAMILY`), then places the graph with `LayoutState::new` and draws the `Scene` that `scene.rs` builds.

**State.**

```rust
struct AppState {
    graph: Graph,                          // immutable after load
    layout: RwSignal<LayoutState>,         // cg-layout
    camera: RwSignal<Camera>,              // cg-renderer
    selected: RwSignal<Option<NodeId>>,    // node open in the overlay
    focus_edge: RwSignal<Option<EdgeId>>,  // edge framed by an arrow click
    hovered: RwSignal<Option<Hit>>,
    filter: RwSignal<Filter>,
    sidebar_open: RwSignal<bool>,
}
```

**Render loop.**
- `request_redraw()` schedules at most one `requestAnimationFrame`. The first frame, a window resize, a pan, a zoom, a hover change and a restored WebGL context call it; nothing else does, so an idle page draws nothing. So does a drag; while the layout simulation is awake, each frame schedules the next.
- `requestAnimationFrame` is driven from Rust.
- Each frame first advances the layout simulation, if awake, by the time since the last frame (1/60 s for the first frame after it wakes), copies the positions into the `Scene` and hands it to the renderer. While the overlay opens or closes, its driver sets the camera and calls `draw_now` in its own animation frame, so the canvas and the panel move together ([viewer](viewer.md)). A fly-to (`canvas::fly_to`) is stepped in the same place, before the ruler and the pinned label are updated, and keeps the loop running until it ends ([navigation](navigation.md)). A frame then calls `render()`.
- The `Picker` is rebuilt lazily after nodes move: at the next pick, or when the layout falls asleep, which also updates the bounds the camera is clamped to.
- The first frame is already at rest (`LayoutState::new`), so nothing glides on load.
- A frame is drawn **only when something changed**: the camera moved, the simulation is awake, hover or filter changed, or an animation is running. When nothing changes, the loop does no work.

**WebGL context loss.** On `webglcontextlost` the canvas calls `preventDefault()` (so the browser restores the context) and drops the renderer; frames are skipped meanwhile. On `webglcontextrestored` it builds a new `Renderer` on the same canvas and sets the scene again, which redraws the glyph atlas, then redraws.

**`?debug` frame readout.** With `?debug` in the URL, a small readout in the bottom-right corner shows the frame rate (from the gaps between consecutive frames under `BURST_GAP_MS`, so it reads 60 while panning and stays still when idle) and the average time `render` takes, over the last 60 frames, updated every 250 ms (`FrameStats`).

**Pointer routing** (on the canvas):

| Pointer-down on | Then |
| --- | --- |
| a node | Moving `DRAG_THRESHOLD_PX` (4) or more starts a drag ([layout](layout.md)); releasing before that is a click, which opens the node's overlay ([viewer](viewer.md)) |
| an edge | Pans like empty space; releasing without having moved `DRAG_THRESHOLD_PX` is an arrow click, which frames and pins it ([navigation](navigation.md)) |
| empty space | Pan; a click without a move clears the pinned arrow |

While the overlay is open (`CanvasState::modal`) the canvas takes no pointer or wheel input. Only one gesture runs at a time. A held node stays lit wherever the pointer goes, shows no tooltip, and stays under the pointer when the wheel zooms. `pointerup`, `pointercancel` and `lostpointercapture` all release it.

**Hover.** On every pointer move that isn't a pan, the canvas picks what is under the pointer (`Picker::pick`). When that changes, `scene::apply_hover` restyles the scene and the renderer gets it again:
- a hovered node is `Hovered`; its direct causes and effects are `Lit`, and so are the edges joining it to them; edges between two lit neighbours stay normal; everything else is `Dimmed`;
- a hovered edge is `Hovered` and its two ends are `Lit`; everything else is `Dimmed`.
The cursor becomes a pointer over a node or an edge. Leaving the canvas clears the hover.

**Tooltips.** After the pointer rests on an item for `TOOLTIP_DELAY_MS` (300 ms) a DOM tooltip appears next to it: a node's full title, only if it was cut short with "…" (`Renderer::title_truncated`) or the node is a pill; an edge's label, else "Cause → Effect". A hover change, a pan or a zoom hides it. The timer checks a hover generation counter, so a stale timer shows nothing.

The wheel and trackpad pinch (a wheel event with `ctrlKey`) zoom at the cursor; the canvas has `touch-action: none`. The camera stays clamped to the graph's bounds.

**First view** (`initial_camera`). With a root: centered on it at the scale that would fit the whole graph (`Camera::fit` with `FIT_PADDING_PX`), between `INITIAL_SCALE_MIN` and `INITIAL_SCALE_MAX`. Without one: `Camera::fit` over the whole graph; if that would be smaller than `INITIAL_SCALE_MIN` (titles unreadable), `INITIAL_SCALE_MIN` on the graph's middle.

The DOM layers (sidebar, overlay) sit above the canvas and receive their own events.

**Time ruler** (timeline mode only):
- A DOM strip pinned to the top of the canvas, hidden in free mode.
- Every drawn frame, `ruler::ticks` turns the visible x range into dates through `LayoutState::timeline()`, and picks the smallest step that keeps ticks `MIN_TICK_SPACING_PX` (90) apart: 1–5000 years, or 1, 3 or 6 months once a year is wide enough. Year ticks fall on round years as historians count them (1900, 100 BCE; never "1 BCE" for a step above 1). Labels use content-model's `format_year` and `MONTHS`; in month mode, January ticks show the year in bold.
- Ticks are placed with `Camera::world_to_screen`, so they line up with the canvas, and the renderer draws a faint gridline under each (`ruler::gridlines` → `Renderer::render`). The signal is only set when the ticks change.

**Landing page.** `#/` lists the graphs in `index.json`. Hidden (`_`) graphs are listed only with `?debug`. If there is exactly one visible graph, the page goes straight to it.

**Accessibility.**
- The canvas is `aria-hidden`. The sidebar's [index](sidebar.md) is the accessible version of the graph.
- Color is never the only signal: categories are named in the legend and the overlay, and kinds differ in fill and font weight.
- `prefers-reduced-motion` is checked by each animation when it starts (the overlay reads it every time a node opens). Animations become a 150 ms crossfade.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `DRAG_THRESHOLD_PX` | `canvas.rs` | 4 | Pointer movement that turns a click into a drag |
| `FIT_PADDING_PX` | `canvas.rs` | 48 | Space around the graph in the first view |
| `INITIAL_SCALE_MIN` | `canvas.rs` | 0.5 | The first view is never more zoomed out than this |
| `INITIAL_SCALE_MAX` | `canvas.rs` | 1.0 | With a root, the first view is never more zoomed in than this |
| `WHEEL_ZOOM` / `PINCH_ZOOM` | `canvas.rs` | 0.0015 / 0.01 | Zoom per wheel pixel / per pinch step |
| `?debug` | URL | off | Shows the frame readout; later, hidden graphs on the landing page |
| `TOOLTIP_DELAY_MS` | `tooltip.rs` | 300 | Hover time before a tooltip appears |

## Tests

- Unit (ruler): decade steps zoomed out, month steps zoomed in, BCE ticks on round historian years, screen x matching the camera.
- Unit: the `?debug` flag, `apply_hover` for a node and an edge, `edge_tooltip` with and without a label; graph choice from the hash.
- e2e ([testing](testing.md)): the graph loads and the node and edge counts match the bundle; the default graph and an unknown graph; pan and cursor-anchored zoom; hover lighting; tooltips; the ruler only in timeline mode; no frames while idle; recovery from a lost WebGL context; the `?debug` readout. Later: `?debug` lists the test graphs on the landing page.
- By hand: no CPU use when idle (check the browser's performance panel). e2e checks that no frames are drawn while idle.

## Changes

- 2026-12-08: A click on an arrow frames and pins it, the camera can fly (`fly_to`), the first view is centered on the root, and the canvas gained `nav.rs` and the pinned label ([M5](../roadmap.md), [navigation](navigation.md)).

- 2026-12-08: A click on a node opens its overlay; while it is open the canvas takes no pan, zoom, drag or hover, and the overlay's transition sets the camera and draws frames itself (`set_modal`, `draw_now`) ([M4](../roadmap.md)).
- 2026-12-08: A press on a node drags it after 4 px; the canvas keeps redrawing while the layout moves ([M3](../roadmap.md)).
- 2026-12-08: WebGL context loss is recovered (new renderer and glyph atlas on restore), and `?debug` shows a frame-rate readout. Checked with Playwright in headless Chromium: `WEBGL_lose_context` lose then restore redraws titles; panning reads 59 fps ([M2](../roadmap.md)).
- 2026-12-08: Time ruler with adaptive ticks and matching canvas gridlines in timeline mode. Checked with Playwright in headless Chromium: ticks line up with gridlines and whiskers on `_stress` and `_feature-test`; no ruler in free mode ([M2](../roadmap.md)).
- 2026-12-08: Hover lights a node's direct neighbours and dims the rest; tooltips show cut-off titles and edge labels after 300 ms. Checked by hand with Playwright in headless Chromium: node hover, edge hover, truncated-title tooltip ([M2](../roadmap.md)).
- 2026-12-08: Drag pans, the wheel and pinch zoom at the cursor, and the first view fits the graph (no smaller than 0.5×) ([M2](../roadmap.md)).
- 2026-12-08: The app loads the graph named in `#/<graph>` (else the first visible one) from the bundle and draws its nodes at their temporary positions ([M2](../roadmap.md)).
- 2026-12-08: Leptos app with a full-window canvas that draws one node box and redraws only on resize. Checked by hand: a release build served under `/causality/` in headless Chrome, at 1× and 2× ([M0](../roadmap.md)).
- 2026-12-08: Planned. Not yet built ([M0](../roadmap.md) and [M2](../roadmap.md)).

## Gotchas

- `cargo test --workspace` builds `cg-app` natively too. Code that only exists on wasm (such as `wgpu::SurfaceTarget::Canvas`) needs a `cfg(target_arch = "wasm32")` gate with a native stub, as in `canvas.rs`.
- Run `trunk` from `crates/app/`. Run `cg bundle … --out crates/app/graphs` first, or the app has nothing to load.
- Routing uses the URL hash (`#/…`), so GitHub Pages never needs to serve unknown paths ([publishing](publishing.md#gotchas)).
