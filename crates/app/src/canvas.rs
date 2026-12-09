//! The canvas: sizes it to the window, owns the renderer and the graph's
//! layout, and redraws only when something changed (`request_redraw`).
//! See `docs/features/app-shell.md`.

use std::cell::RefCell;
use std::rc::Rc;

use cg_content_model::Graph;
use cg_layout::LayoutState;
use cg_renderer::{Camera, Hit, NodeKind, Picker, Rect, Renderer, Scene};
use leptos::prelude::{RwSignal, Set, WithUntracked};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{HtmlCanvasElement, PointerEvent, WheelEvent};

use crate::ruler::{self, Tick};
use crate::scene;
use crate::tooltip::{TOOLTIP_DELAY_MS, Tip};

/// The canvas titles' font, matching `@font-face` in `style.css`.
const FONT_FAMILY: &str = "'Source Sans 3', system-ui, sans-serif";

/// Space kept around the graph by the first `fit`, in CSS pixels.
const FIT_PADDING_PX: f32 = 48.0;
/// The first view never starts more zoomed out than this, so titles stay
/// readable; a larger graph opens on its root (or its middle) instead.
const INITIAL_SCALE_MIN: f32 = 0.5;
/// Wheel zoom speed: the scale changes by `exp(-deltaY × this)`.
const WHEEL_ZOOM: f32 = 0.0015;
/// Pinch zoom speed (trackpads send pinches as wheel events with `ctrlKey`).
const PINCH_ZOOM: f32 = 0.01;

pub(crate) type Shared = Rc<RefCell<CanvasState>>;

pub(crate) struct CanvasState {
    canvas: HtmlCanvasElement,
    /// `None` while the WebGL context is lost.
    pub(crate) renderer: Option<Renderer>,
    pub(crate) graph: Graph,
    layout: LayoutState,
    pub(crate) scene: Scene,
    pub(crate) picker: Picker,
    /// What the pointer is over.
    pub(crate) hovered: Option<Hit>,
    /// The pointer over the canvas, in CSS pixels.
    pointer: Option<[f32; 2]>,
    tooltip: RwSignal<Option<Tip>>,
    ruler: RwSignal<Vec<Tick>>,
    /// Bumped on every hover change, so a pending tooltip timer can tell it is stale.
    hover_generation: u32,
    /// Where the camera may go: the graph, so it never scrolls away.
    bounds: Rect,
    pub(crate) camera: Camera,
    /// The pointer that is panning, and its last position in CSS pixels.
    pan: Option<(i32, [f32; 2])>,
    /// A frame is already scheduled with `requestAnimationFrame`.
    frame_pending: bool,
    /// Frame timing for the `?debug` readout.
    stats: Option<FrameStats>,
    /// Frames drawn so far.
    pub(crate) frames: u64,
}

/// Frame timing for the `?debug` readout: frames per second while frames
/// follow each other (panning, zooming), and the time `render` takes.
struct FrameStats {
    readout: RwSignal<String>,
    last_frame: Option<f64>,
    /// Recent gaps between consecutive frames, and recent render times, in ms.
    gaps: std::collections::VecDeque<f64>,
    work: std::collections::VecDeque<f64>,
    last_shown: f64,
}

/// Frames further apart than this are separate bursts, not a frame rate.
const BURST_GAP_MS: f64 = 100.0;
/// How many frames the readout averages, and how often it updates.
const STATS_WINDOW: usize = 60;
const STATS_EVERY_MS: f64 = 250.0;

impl FrameStats {
    fn record(&mut self, timestamp: f64, work_ms: f64) {
        if let Some(last) = self.last_frame
            && timestamp - last < BURST_GAP_MS
        {
            push_bounded(&mut self.gaps, timestamp - last);
        }
        self.last_frame = Some(timestamp);
        push_bounded(&mut self.work, work_ms);
        if timestamp - self.last_shown >= STATS_EVERY_MS {
            self.last_shown = timestamp;
            let avg = |q: &std::collections::VecDeque<f64>| q.iter().sum::<f64>() / q.len().max(1) as f64;
            let fps = if self.gaps.is_empty() { "–".to_string() } else { format!("{:.0}", 1000.0 / avg(&self.gaps)) };
            self.readout.set(format!("{fps} fps · render {:.1} ms", avg(&self.work)));
        }
    }
}

fn push_bounded(q: &mut std::collections::VecDeque<f64>, v: f64) {
    if q.len() == STATS_WINDOW {
        q.pop_front();
    }
    q.push_back(v);
}

impl CanvasState {
    /// The canvas size in CSS pixels.
    pub(crate) fn viewport(&self) -> [f32; 2] {
        [self.canvas.client_width() as f32, self.canvas.client_height() as f32]
    }
}

/// The DOM layers the canvas drives: tooltips, the time ruler, and the
/// `?debug` frame readout (`None` without `?debug`).
pub struct Overlays {
    pub tooltip: RwSignal<Option<Tip>>,
    pub ruler: RwSignal<Vec<Tick>>,
    pub fps: Option<RwSignal<String>>,
}

/// Sets up the renderer on `canvas`, places `graph`, and draws the first frame.
pub async fn start(canvas: HtmlCanvasElement, graph: Graph, overlays: Overlays) -> Result<(), String> {
    load_fonts().await;
    let layout = LayoutState::new(&graph);
    let scene = scene::build(&graph, &layout);
    let renderer = new_renderer(&canvas, &scene).await?;
    let bounds = scene.bounds().unwrap_or(Rect { min: [0.0, 0.0], max: [0.0, 0.0] });
    let viewport = [canvas.client_width() as f32, canvas.client_height() as f32];
    let root = graph.overview.root.as_deref().and_then(|r| graph.nodes.iter().position(|n| n.id == r));
    let camera = initial_camera(bounds, viewport, root.map(|i| scene.nodes[i].center));
    let picker = Picker::new(&scene);
    let state = Rc::new(RefCell::new(CanvasState {
        canvas: canvas.clone(),
        renderer: Some(renderer),
        graph,
        layout,
        scene,
        picker,
        hovered: None,
        pointer: None,
        tooltip: overlays.tooltip,
        ruler: overlays.ruler,
        hover_generation: 0,
        bounds,
        camera,
        pan: None,
        frame_pending: false,
        stats: overlays.fps.map(|readout| FrameStats {
            readout,
            last_frame: None,
            gaps: Default::default(),
            work: Default::default(),
            last_shown: 0.0,
        }),
        frames: 0,
    }));
    listen_pointer(&canvas, &state)?;
    listen_context_loss(&canvas, &state)?;
    #[cfg(feature = "test-hooks")]
    crate::test_hooks::install(&state);

    let on_resize = {
        let state = state.clone();
        Closure::<dyn FnMut()>::new(move || {
            {
                let mut s = state.borrow_mut();
                let (w, h, r) = fit_to_window(&s.canvas);
                if let Some(renderer) = &mut s.renderer {
                    renderer.resize(w, h, r);
                }
            }
            request_redraw(&state);
        })
    };
    window()
        .add_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref())
        .map_err(|e| format!("{e:?}"))?;
    on_resize.forget(); // lives as long as the page

    request_redraw(&state);
    Ok(())
}

/// A renderer on `canvas`, sized to the window, drawing `scene`. Building
/// it draws the title atlas, so it is also how a lost context is restored.
async fn new_renderer(canvas: &HtmlCanvasElement, scene: &Scene) -> Result<Renderer, String> {
    let (width, height, ratio) = fit_to_window(canvas);
    let text = cg_renderer::platform_text(FONT_FAMILY);
    let mut renderer =
        Renderer::new(surface_target(canvas)?, width, height, ratio, text).await.map_err(|e| e.to_string())?;
    renderer.set_scene(scene);
    Ok(renderer)
}

/// The browser can take the WebGL context away (GPU reset, too many
/// contexts). Drop the renderer when that happens, and build a new one, with
/// a new glyph atlas, when the context comes back.
fn listen_context_loss(canvas: &HtmlCanvasElement, state: &Shared) -> Result<(), String> {
    on(canvas, "webglcontextlost", state, |s, e: web_sys::Event| {
        e.prevent_default(); // tells the browser we want the context restored
        s.renderer = None;
        s.tooltip.set(None);
        false
    })?;
    on_shared(canvas, "webglcontextrestored", state, |state, _: web_sys::Event| {
        let state = state.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let (canvas, scene) = {
                let s = state.borrow();
                (s.canvas.clone(), s.scene.clone())
            };
            match new_renderer(&canvas, &scene).await {
                Ok(renderer) => {
                    state.borrow_mut().renderer = Some(renderer);
                    request_redraw(&state);
                }
                Err(e) => web_sys::console::error_1(&format!("Couldn't restore WebGL: {e}").into()),
            }
        });
        false
    })
}

/// Waits until both weights of the title font are loaded, so the glyph atlas
/// isn't drawn with a fallback font. A font that fails to load is skipped:
/// titles then use the fallback.
async fn load_fonts() {
    let Some(document) = window().document() else { return };
    for weight in [400, 700] {
        let promise = document.fonts().load(&format!("{weight} 16px {FONT_FAMILY}"));
        let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
    }
}

/// The whole graph if it fits at a readable scale; otherwise a readable
/// scale centered on `root` (or on the graph's middle).
fn initial_camera(bounds: Rect, viewport: [f32; 2], root: Option<[f32; 2]>) -> Camera {
    let fit = Camera::fit(bounds, viewport, FIT_PADDING_PX);
    if fit.scale >= INITIAL_SCALE_MIN {
        return fit;
    }
    Camera { center: root.unwrap_or(fit.center), scale: INITIAL_SCALE_MIN }
}

/// Drag on the canvas pans; the wheel and trackpad pinch zoom at the cursor.
fn listen_pointer(canvas: &HtmlCanvasElement, state: &Shared) -> Result<(), String> {
    on(canvas, "pointerdown", state, |s, e: PointerEvent| {
        if e.button() != 0 {
            return false;
        }
        let _ = s.canvas.set_pointer_capture(e.pointer_id());
        s.pan = Some((e.pointer_id(), [e.offset_x() as f32, e.offset_y() as f32]));
        s.tooltip.set(None);
        false
    })?;
    on_shared(canvas, "pointermove", state, |state, e: PointerEvent| {
        let p = [e.offset_x() as f32, e.offset_y() as f32];
        let mut s = state.borrow_mut();
        s.pointer = Some(p);
        match s.pan {
            Some((id, last)) if id == e.pointer_id() => {
                let bounds = s.bounds;
                s.camera.pan_by([p[0] - last[0], p[1] - last[1]]);
                s.camera.clamp_to(bounds);
                s.pan = Some((id, p));
                true
            }
            _ => {
                let viewport = s.viewport();
                let world = s.camera.screen_to_world(p, viewport);
                let hit = s.picker.pick(world, s.camera.scale);
                drop(s);
                set_hover(state, hit)
            }
        }
    })?;
    on_shared(canvas, "pointerleave", state, |state, _: PointerEvent| {
        state.borrow_mut().pointer = None;
        set_hover(state, None)
    })?;
    for end in ["pointerup", "pointercancel"] {
        on(canvas, end, state, |s, e: PointerEvent| {
            if s.pan.is_some_and(|(id, _)| id == e.pointer_id()) {
                s.pan = None;
            }
            false
        })?;
    }
    on(canvas, "wheel", state, |s, e: WheelEvent| {
        e.prevent_default(); // no page zoom or scroll
        let line = match e.delta_mode() {
            WheelEvent::DOM_DELTA_LINE => 16.0,
            WheelEvent::DOM_DELTA_PAGE => s.viewport()[1],
            _ => 1.0,
        };
        s.tooltip.set(None);
        let speed = if e.ctrl_key() { PINCH_ZOOM } else { WHEEL_ZOOM };
        let factor = (-(e.delta_y() as f32) * line * speed).exp();
        let viewport = s.viewport();
        s.camera.zoom_at([e.offset_x() as f32, e.offset_y() as f32], factor, viewport);
        s.camera.clamp_to(s.bounds);
        true
    })?;
    Ok(())
}

/// Changes what the pointer is over: restyles the scene (hover lighting),
/// updates the cursor, and schedules the tooltip. Returns whether to redraw.
fn set_hover(state: &Shared, hit: Option<Hit>) -> bool {
    let mut s = state.borrow_mut();
    if s.hovered == hit {
        return false;
    }
    s.hovered = hit;
    s.hover_generation = s.hover_generation.wrapping_add(1);
    s.tooltip.set(None);
    let CanvasState { scene, renderer, .. } = &mut *s;
    scene::apply_hover(scene, hit);
    if let Some(renderer) = renderer {
        renderer.set_scene(scene);
    }
    let _ = s.canvas.style().set_property("cursor", if hit.is_some() { "pointer" } else { "" });

    if hit.is_some() {
        let generation = s.hover_generation;
        let state = state.clone();
        let show = Closure::once_into_js(move || {
            let s = state.borrow();
            if s.hover_generation != generation || s.pan.is_some() {
                return;
            }
            if let (Some(text), Some(at)) = (tooltip_text(&s), s.pointer) {
                s.tooltip.set(Some(Tip { text, at }));
            }
        });
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(show.unchecked_ref(), TOOLTIP_DELAY_MS);
    }
    true
}

/// What the hovered item's tooltip says, if it has one: a node's title only
/// when it was cut short or the node is drawn as a pill; an edge's label.
fn tooltip_text(s: &CanvasState) -> Option<String> {
    match s.hovered? {
        Hit::Node(i) => {
            let node = &s.scene.nodes[i];
            let pill = node.kind == NodeKind::Minor && cg_renderer::lod::is_pill(s.camera.scale);
            let truncated = s.renderer.as_ref().is_some_and(|r| r.title_truncated(i));
            (truncated || pill).then(|| node.title.clone())
        }
        Hit::Edge(i) => Some(scene::edge_tooltip(&s.graph, &s.scene.edges[i])),
    }
}

/// Adds a listener for the life of the page. `handler` returns whether the
/// frame needs redrawing.
fn on<E: JsCast + 'static>(
    target: &web_sys::EventTarget,
    event: &str,
    state: &Shared,
    handler: impl Fn(&mut CanvasState, E) -> bool + 'static,
) -> Result<(), String> {
    on_shared(target, event, state, move |state, e| handler(&mut state.borrow_mut(), e))
}

/// Like [`on`], for handlers that need the shared state itself (to borrow
/// it in steps, or to hand it to a timer).
fn on_shared<E: JsCast + 'static>(
    target: &web_sys::EventTarget,
    event: &str,
    state: &Shared,
    handler: impl Fn(&Shared, E) -> bool + 'static,
) -> Result<(), String> {
    let state = state.clone();
    let closure = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        let redraw = handler(&state, e.unchecked_into());
        if redraw {
            request_redraw(&state);
        }
    });
    let options = web_sys::AddEventListenerOptions::new();
    options.set_passive(false); // the wheel handler calls preventDefault
    target
        .add_event_listener_with_callback_and_add_event_listener_options(event, closure.as_ref().unchecked_ref(), &options)
        .map_err(|e| format!("{e:?}"))?;
    closure.forget(); // lives as long as the page
    Ok(())
}

/// Schedules one frame, unless one is already pending. Nothing is drawn
/// while nothing changes.
fn request_redraw(state: &Shared) {
    if std::mem::replace(&mut state.borrow_mut().frame_pending, true) {
        return;
    }
    let state = state.clone();
    let frame = Closure::once_into_js(move |timestamp: f64| {
        let mut s = state.borrow_mut();
        s.frame_pending = false;
        let started = now();
        let ticks = match s.layout.timeline() {
            Some(t) => ruler::ticks(&t, &s.camera, s.viewport()),
            None => Vec::new(),
        };
        let gridlines = ruler::gridlines(&ticks);
        if s.ruler.with_untracked(|old| *old != ticks) {
            s.ruler.set(ticks);
        }
        let CanvasState { renderer, camera, .. } = &mut *s;
        let Some(renderer) = renderer else { return };
        renderer.render(camera, &gridlines);
        s.frames += 1;
        let work = now() - started;
        if let Some(stats) = &mut s.stats {
            stats.record(timestamp, work);
        }
    });
    window()
        .request_animation_frame(frame.unchecked_ref())
        .expect("requestAnimationFrame");
}

/// Sets the canvas's drawing-buffer size to its CSS size times the device
/// pixel ratio, so it stays sharp. Returns (width, height, ratio).
fn fit_to_window(canvas: &HtmlCanvasElement) -> (u32, u32, f32) {
    let ratio = window().device_pixel_ratio();
    let width = ((canvas.client_width() as f64 * ratio).round() as u32).max(1);
    let height = ((canvas.client_height() as f64 * ratio).round() as u32).max(1);
    canvas.set_width(width);
    canvas.set_height(height);
    (width, height, ratio as f32)
}

/// Milliseconds from `performance.now()`.
fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

fn window() -> web_sys::Window {
    web_sys::window().expect("no window")
}

#[cfg(target_arch = "wasm32")]
fn surface_target(canvas: &HtmlCanvasElement) -> Result<wgpu::SurfaceTarget<'static>, String> {
    Ok(wgpu::SurfaceTarget::Canvas(canvas.clone()))
}

/// The app only runs in a browser; this lets `cargo test --workspace` build it natively.
#[cfg(not(target_arch = "wasm32"))]
fn surface_target(_: &HtmlCanvasElement) -> Result<wgpu::SurfaceTarget<'static>, String> {
    Err("not running in a browser".into())
}
