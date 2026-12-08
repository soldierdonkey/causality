# app-shell

The `cg-app` crate's frame. It mounts the Leptos app and holds the app state. It runs the render loop, routes pointer events between the canvas and the DOM, and draws the time ruler, tooltips and landing page. It also covers the workspace files. The overlay, navigation, sidebar, filters and persistence have their own docs.

## Files

- `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`: the workspace (edition 2024, shared `[workspace.dependencies]`, a size-optimized release profile), and the stable toolchain with the `wasm32-unknown-unknown` target.
- `crates/app/Cargo.toml`: leptos 0.8 (`csr`), `cg-layout`, `cg-renderer`, wgpu (for `SurfaceTarget::Canvas`), web-sys, wasm-bindgen. pulldown-cmark and zip arrive with their features.
- `crates/app/index.html`: the Trunk entry point (`data-wasm-opt="z"` in release builds). M1 adds `<link data-trunk rel="copy-dir" href="graphs">` to copy the bundle into `dist/`; Trunk fails if the folder is missing, so it waits for `cg bundle`.
- `crates/app/style.css`: page layout (full-window `.graph-canvas`, `.canvas-error`); later overlay and sidebar styles, transitions.
- `crates/app/src/main.rs`: mounts the app and the canvas, and shows a message if the renderer can't start. Fetching `graphs/index.json` arrives in M2.
- `crates/app/src/state.rs` (planned): `AppState`.
- `crates/app/src/canvas.rs`: renderer setup, sizing the canvas to the window and the device pixel ratio, `request_redraw()`. Pointer routing and building the `Scene` from a graph arrive in M2; M0 draws one fixed node box.
- `crates/app/src/ruler.rs` (planned): sticky time ruler.
- `crates/app/src/tooltip.rs` (planned): DOM tooltips (full node title, edge label).
- `crates/app/src/landing.rs` (planned): the graph list at `#/`.
- `crates/app/graphs/` (generated, not tracked): output of `cg bundle`.

## How it works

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
- M0: `request_redraw()` schedules at most one `requestAnimationFrame`; the first frame and each window resize call it. The steps below arrive with the layout and camera.
- `requestAnimationFrame` is driven from Rust.
- Each frame, it advances the layout simulation (if awake) and any camera animation. It then rebuilds the parts of the `Scene` that changed and calls `render()`.
- A frame is drawn **only when something changed**: the camera moved, the simulation is awake, hover or filter changed, or an animation is running. When nothing changes, the loop does no work.

**Pointer routing** (on the canvas):

| Pointer-down on | Then |
| --- | --- |
| a node | Moving more than 4 px starts a drag ([layout](layout.md)); releasing before that is a click, which opens the node ([viewer](viewer.md)) |
| an edge | Arrow click ([navigation](navigation.md)) |
| empty space | Pan |

The wheel and pinch zoom. The DOM layers (sidebar, overlay) sit above the canvas and receive their own events.

**Time ruler** (timeline mode only):
- A DOM strip pinned to the top of the canvas.
- Its ticks adapt to zoom (centuries → decades → years → months), and are placed with `Camera::world_to_screen`, so they line up with the canvas.
- The renderer draws matching faint vertical gridlines.

**Landing page.** `#/` lists the graphs in `index.json`. Hidden (`_`) graphs are listed only with `?debug`. If there is exactly one visible graph, the page goes straight to it.

**Accessibility.**
- The canvas is `aria-hidden`. The sidebar's [index](sidebar.md) is the accessible version of the graph.
- Color is never the only signal: categories are named in the legend and the overlay, and kinds differ in fill and font weight.
- `prefers-reduced-motion` is read once into state. Every animation checks it and becomes a 150 ms crossfade.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `CLICK_SLOP_PX` | `canvas.rs` | 4 | Pointer movement that turns a click into a drag |
| `?debug` | URL | off | Shows hidden graphs on the landing page |

## Tests

- e2e ([testing](testing.md)): the graph loads; the node count matches the bundle; pan and zoom change the camera; `?debug` lists the test graphs.
- By hand: no CPU use when idle (check the browser's performance panel).

## Changes

- 2026-12-08: Leptos app with a full-window canvas that draws one node box and redraws only on resize. Checked by hand: a release build served under `/causality/` in headless Chrome, at 1× and 2× ([M0](../todo/general-m0-scaffold.md)).
- 2026-12-08: Planned. Not yet built ([M0](../todo/general-m0-scaffold.md) and [M2](../todo/renderer-m2-draw-graph.md)).

## Gotchas

- `cargo test --workspace` builds `cg-app` natively too. Code that only exists on wasm (such as `wgpu::SurfaceTarget::Canvas`) needs a `cfg(target_arch = "wasm32")` gate with a native stub, as in `canvas.rs`.
- Run `trunk` from `crates/app/`. Run `cg bundle … --out crates/app/graphs` first, or the app has nothing to load.
- Routing uses the URL hash (`#/…`), so GitHub Pages never needs to serve unknown paths ([publishing](publishing.md#gotchas)).
