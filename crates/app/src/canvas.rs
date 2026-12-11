//! The canvas: sizes it to the window, owns the renderer and the graph's
//! layout, turns pointer events into pans, zooms and drags, and redraws only
//! when something changed (`request_redraw`) or the layout is still moving.
//! See `docs/features/app-shell.md`.

use std::cell::RefCell;
use std::rc::Rc;

use cg_content_model::Graph;
use cg_layout::LayoutState;
use cg_renderer::{Camera, Flight, Hit, NodeKind, Picker, Rect, Renderer, Scene};
use leptos::prelude::{RwSignal, Set, WithUntracked};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{HtmlCanvasElement, PointerEvent, WheelEvent};

use crate::filters::Filter;
use crate::nav;
use crate::overlay;
use crate::persistence;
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
/// With a root, the first view is centered on it at the scale that would fit
/// the whole graph, but no closer than this.
const INITIAL_SCALE_MAX: f32 = 1.0;
/// Wheel zoom speed: the scale changes by `exp(-deltaY × this)`.
const WHEEL_ZOOM: f32 = 0.0015;
/// Pinch zoom speed (trackpads send pinches as wheel events with `ctrlKey`).
const PINCH_ZOOM: f32 = 0.01;
/// A press on a node or an arrow becomes a drag once the pointer moves this
/// far, in CSS pixels. Less is a click.
const DRAG_THRESHOLD_PX: f32 = 4.0;
/// How long a pan to reveal a node takes, in ms ([`pan_to`]).
const PAN_MS: f64 = 250.0;
/// The time simulated by the first frame after the layout wakes, in seconds.
const FIRST_STEP_S: f32 = 1.0 / 60.0;

/// The most the timeline can be compacted to (a factor of its automatic width).
pub(crate) const TIME_SCALE_MIN: f64 = 0.03;

/// A pointer held down on a node: a click so far, or a drag.
#[derive(Clone, Copy)]
struct Press {
    pointer: i32,
    node: usize,
    /// Where it went down, in CSS pixels.
    start: [f32; 2],
    dragging: bool,
}

/// A pointer panning the view. A press on an arrow that never moves is a
/// click on it.
#[derive(Clone, Copy)]
struct Pan {
    pointer: i32,
    /// Where the pointer was at the last move, and where it went down.
    last: [f32; 2],
    start: [f32; 2],
    /// The edge (arrow) the press began on, if any.
    edge: Option<usize>,
    /// The pointer went further than `DRAG_THRESHOLD_PX`: not a click.
    moved: bool,
}

/// The path of a camera animation.
enum Path {
    /// A van Wijk-Nuij flight ([`fly_to`]): zooms out while it pans.
    Flight(Flight),
    /// A pan at constant zoom ([`pan_to`]).
    Pan { from: Camera, to: Camera },
}

impl Path {
    /// The camera `t` (0 to 1) of the way.
    fn at(&self, t: f32) -> Camera {
        match self {
            Path::Flight(flight) => flight.at(t),
            Path::Pan { from, to } => {
                let t = t.clamp(0.0, 1.0);
                let e = t * t * (3.0 - 2.0 * t);
                Camera {
                    center: [from.center[0] + (to.center[0] - from.center[0]) * e, from.center[1] + (to.center[1] - from.center[1]) * e],
                    scale: from.scale,
                }
            }
        }
    }
}

/// A camera animation in progress ([`fly_to`], [`pan_to`]).
struct Fly {
    flight: Path,
    /// The timestamp of the first frame, once there is one.
    started: Option<f64>,
    /// In ms.
    duration: f64,
}

/// What a press that ended without dragging was a click on.
enum Click {
    Node(usize),
    Edge(usize),
    Empty,
}

pub(crate) type Shared = Rc<RefCell<CanvasState>>;

pub(crate) struct CanvasState {
    canvas: HtmlCanvasElement,
    /// `None` while the WebGL context is lost.
    pub(crate) renderer: Option<Renderer>,
    pub(crate) graph: Graph,
    pub(crate) layout: LayoutState,
    pub(crate) scene: Scene,
    pub(crate) picker: Picker,
    /// Nodes have moved since `picker` was built.
    picker_stale: bool,
    press: Option<Press>,
    /// The timestamp of the last frame that stepped the layout, while awake.
    last_step: Option<f64>,
    /// What the pointer is over.
    pub(crate) hovered: Option<Hit>,
    /// The pointer over the canvas, in CSS pixels.
    pointer: Option<[f32; 2]>,
    /// The overlay is open (or opening or closing): the canvas takes no pan,
    /// zoom, drag or hover.
    modal: bool,
    /// Opens a node's overlay on a click.
    pub(crate) overlay: overlay::Handle,
    tooltip: RwSignal<Option<Tip>>,
    ruler: RwSignal<Vec<Tick>>,
    /// The pinned edge's label, at the edge's midpoint on screen.
    pinned_label: RwSignal<Option<Tip>>,
    /// The arrow that stays highlighted after a click on it (an index into
    /// `scene.edges`), until something else is clicked.
    pinned: Option<usize>,
    /// The node the sidebar's index has focus on, lit like a hovered one.
    highlight: Option<usize>,
    /// What the sidebar's filters grey.
    pub(crate) filter: Filter,
    /// Where the canvas's left edge was, in CSS pixels from the window's, at
    /// the last resize: when the sidebar opens or closes, the camera moves
    /// by the same amount so nodes keep their place on screen.
    left: f32,
    /// The timeline's compaction (1 is the automatic scale), for the sidebar's slider.
    pub(crate) time_scale: RwSignal<f64>,
    /// A message for the reader, such as "no such event".
    pub(crate) notice: RwSignal<Option<String>>,
    /// The camera is flying to a new view.
    fly: Option<Fly>,
    /// Whether this graph has a saved layout.
    saved: RwSignal<bool>,
    /// Bumped on every hover change, so a pending tooltip timer can tell it is stale.
    hover_generation: u32,
    /// Where the camera may go: the graph, so it never scrolls away.
    bounds: Rect,
    pub(crate) camera: Camera,
    /// The pointer that is panning.
    pan: Option<Pan>,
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

    /// The canvas's top-left corner in CSS pixels from the window's: where
    /// the sidebar ends, and 0 without one.
    pub(crate) fn origin(&self) -> [f32; 2] {
        let r = self.canvas.get_bounding_client_rect();
        [r.left() as f32, r.top() as f32]
    }

    /// The world point under a pointer position in CSS pixels.
    fn world_at(&self, p: [f32; 2]) -> [f32; 2] {
        self.camera.screen_to_world(p, self.viewport())
    }

    /// What is under a pointer position, with nodes where they are now.
    fn pick(&mut self, p: [f32; 2]) -> Option<Hit> {
        self.refresh_picker();
        self.picker.pick(self.world_at(p), self.camera.scale)
    }

    fn refresh_picker(&mut self) {
        if std::mem::take(&mut self.picker_stale) {
            self.picker = Picker::new(&self.scene);
        }
    }

    /// Steps the layout to the frame at `timestamp` (ms) and moves the drawn
    /// nodes. Does nothing while the layout is asleep.
    fn advance(&mut self, timestamp: f64) {
        let seconds = self.last_step.map_or(FIRST_STEP_S, |last| ((timestamp - last) / 1000.0) as f32);
        if self.layout.step(seconds) {
            self.last_step = Some(timestamp);
            self.sync_scene();
        }
        if self.layout.is_asleep() {
            self.last_step = None;
            if self.picker_stale {
                self.refresh_picker();
                // Nodes may have been dragged beyond the old edges.
                self.bounds = self.scene.bounds().unwrap_or(self.bounds);
            }
        }
    }

    /// Copies the layout's positions into the scene and hands it to the renderer.
    fn sync_scene(&mut self) {
        for (node, &center) in self.scene.nodes.iter_mut().zip(self.layout.positions()) {
            node.center = center;
        }
        if let Some(renderer) = &mut self.renderer {
            renderer.set_scene(&self.scene);
        }
        self.picker_stale = true;
    }

    /// With reduced motion, puts every node where the layout is going at
    /// once instead of letting it glide ([`LayoutState::settle_now`]).
    fn settle_for_reduced_motion(&mut self) {
        if prefers_reduced_motion() && !self.layout.is_asleep() {
            self.layout.settle_now();
            self.sync_scene();
        }
    }

    /// Moves the camera along the flight, for the frame at `timestamp`.
    fn step_fly(&mut self, timestamp: f64) {
        let Some(fly) = &mut self.fly else { return };
        let started = *fly.started.get_or_insert(timestamp);
        let t = ((timestamp - started) / fly.duration) as f32;
        self.camera = fly.flight.at(t);
        if t >= 1.0 {
            self.fly = None;
        }
    }

    /// Whether the camera is flying to a new view.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn is_flying(&self) -> bool {
        self.fly.is_some()
    }

    /// The arrow a click pinned, if any.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn pinned_edge(&self) -> Option<&cg_renderer::SceneEdge> {
        self.scene.edges.get(self.pinned?)
    }

    /// The pinned arrow's label, at the middle of the arrow on screen.
    fn pinned_tip(&mut self) -> Option<Tip> {
        let edge = self.pinned?;
        self.refresh_picker();
        let mid = self.picker.paths().get(edge)?.as_ref()?.midpoint();
        Some(Tip {
            text: scene::edge_tooltip(&self.graph, &self.scene.edges[edge]),
            at: self.camera.world_to_screen(mid, self.viewport()),
        })
    }

    fn set_cursor(&self, cursor: &str) {
        let _ = self.canvas.style().set_property("cursor", cursor);
    }
}

/// The DOM layers the canvas drives: tooltips, the pinned arrow's label, the
/// time ruler, whether the layout buttons show, the node overlay, and the `?debug` frame readout
/// (`None` without `?debug`).
pub struct Overlays {
    pub overlay: overlay::Handle,
    pub time_scale: RwSignal<f64>,
    pub notice: RwSignal<Option<String>>,
    pub tooltip: RwSignal<Option<Tip>>,
    pub pinned_label: RwSignal<Option<Tip>>,
    pub ruler: RwSignal<Vec<Tick>>,
    pub saved: RwSignal<bool>,
    pub fps: Option<RwSignal<String>>,
}

/// Sets up the renderer on `canvas`, places `graph` (with the reader's saved
/// layout), and draws the first frame. Returns the canvas state, for the
/// buttons that act on it.
pub(crate) async fn start(
    canvas: HtmlCanvasElement,
    graph: Graph,
    overlays: Overlays,
    focus: Option<&str>,
) -> Result<Shared, String> {
    load_fonts().await;
    let mut layout = LayoutState::new(&graph);
    if let Some(saved) = persistence::load(&graph) {
        layout.restore(&saved);
        overlays.saved.set(true);
    }
    let scene = scene::build(&graph, &layout);
    let renderer = new_renderer(&canvas, &scene).await?;
    let bounds = scene.bounds().unwrap_or(Rect { min: [0.0, 0.0], max: [0.0, 0.0] });
    let viewport = [canvas.client_width() as f32, canvas.client_height() as f32];
    // The first view is centered on the node a deep link names, else on the root.
    let find = |id: &str| graph.nodes.iter().position(|n| n.id == id);
    let first = focus.and_then(find).or_else(|| graph.overview.root.as_deref().and_then(find));
    let camera = initial_camera(bounds, viewport, first.map(|i| scene.nodes[i].center));
    let picker = Picker::new(&scene);
    let state = Rc::new(RefCell::new(CanvasState {
        canvas: canvas.clone(),
        renderer: Some(renderer),
        graph,
        layout,
        scene,
        picker,
        picker_stale: false,
        press: None,
        last_step: None,
        hovered: None,
        pointer: None,
        modal: false,
        overlay: overlays.overlay.clone(),
        tooltip: overlays.tooltip,
        pinned_label: overlays.pinned_label,
        pinned: None,
        highlight: None,
        filter: Filter::default(),
        left: canvas.get_bounding_client_rect().left() as f32,
        notice: overlays.notice,
        time_scale: overlays.time_scale,
        fly: None,
        ruler: overlays.ruler,
        saved: overlays.saved,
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
    overlays.overlay.attach(&state);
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
                // The sidebar opened or closed: the canvas's left edge moved, and
                // its middle with it. Move the camera half as far, so nodes stay
                // where they were in the window.
                let left = s.canvas.get_bounding_client_rect().left() as f32;
                if left != s.left {
                    let shift = (left - s.left) / (2.0 * s.camera.scale);
                    s.camera.center[0] += shift;
                    let camera = s.camera;
                    if let Some(fly) = &mut s.fly {
                        // A flight in progress aims for a view in the old canvas.
                        fly.flight = Path::Pan { from: camera, to: camera };
                    }
                    s.left = left;
                }
            }
            request_redraw(&state);
        })
    };
    window()
        .add_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref())
        .map_err(|e| format!("{e:?}"))?;
    // The window's size isn't the only thing that resizes the canvas: so does the sidebar.
    let observer = web_sys::ResizeObserver::new(on_resize.as_ref().unchecked_ref()).map_err(|e| format!("{e:?}"))?;
    observer.observe(&canvas);
    on_resize.forget(); // lives as long as the page

    request_redraw(&state);
    Ok(state)
}

/// **Reset layout:** forgets the saved layout, and the nodes glide back to
/// where the graph put them.
pub(crate) fn reset_layout(state: &Shared) {
    {
        let mut s = state.borrow_mut();
        persistence::clear(&s.graph);
        s.press = None;
        s.layout.reset();
        s.settle_for_reduced_motion();
        s.saved.set(false);
    }
    request_redraw(state);
}

/// **Download layout:** the files that would make the published graph look
/// like this one does now.
pub(crate) fn download_layout(state: &Shared) -> Result<persistence::Downloaded, String> {
    let s = state.borrow();
    if s.layout.time_scale() < 1.0 {
        return Err("The timeline is compacted, so these positions wouldn't fit the published graph. Set the time scale back to 100% in the sidebar and download again.".into());
    }
    persistence::download(&s.graph, &s.layout.file_changes(&s.graph))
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
                Ok(mut renderer) => {
                    // Nodes may have moved while it was being built.
                    renderer.set_scene(&state.borrow().scene);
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

/// The first view. With a root: centered on it, at the scale that would fit
/// the whole graph, within `INITIAL_SCALE_MIN`–`INITIAL_SCALE_MAX`. Without
/// one: the whole graph, or, if that is too small to read, a readable scale
/// centered on the graph's middle.
fn initial_camera(bounds: Rect, viewport: [f32; 2], root: Option<[f32; 2]>) -> Camera {
    let fit = Camera::fit(bounds, viewport, FIT_PADDING_PX);
    match root {
        Some(center) => Camera { center, scale: fit.scale.clamp(INITIAL_SCALE_MIN, INITIAL_SCALE_MAX) },
        None if fit.scale >= INITIAL_SCALE_MIN => fit,
        None => Camera { center: fit.center, scale: INITIAL_SCALE_MIN },
    }
}

/// A drag on a node moves it; a drag elsewhere pans; the wheel and trackpad
/// pinch zoom at the cursor.
fn listen_pointer(canvas: &HtmlCanvasElement, state: &Shared) -> Result<(), String> {
    on(canvas, "pointerdown", state, |s, e: PointerEvent| {
        // One gesture at a time.
        if s.modal || e.button() != 0 || s.press.is_some() || s.pan.is_some() {
            return false;
        }
        let _ = s.canvas.set_pointer_capture(e.pointer_id());
        let p = [e.offset_x() as f32, e.offset_y() as f32];
        let hit = s.pick(p);
        match hit {
            Some(Hit::Node(node)) => {
                s.press = Some(Press { pointer: e.pointer_id(), node, start: p, dragging: false });
            }
            _ => {
                let edge = if let Some(Hit::Edge(i)) = hit { Some(i) } else { None };
                s.pan = Some(Pan { pointer: e.pointer_id(), last: p, start: p, edge, moved: false });
            }
        }
        // The reader takes over from any flight.
        s.fly = None;
        s.tooltip.set(None);
        false
    })?;
    on_shared(canvas, "pointermove", state, |state, e: PointerEvent| {
        let p = [e.offset_x() as f32, e.offset_y() as f32];
        let mut s = state.borrow_mut();
        if s.modal {
            return false;
        }
        s.pointer = Some(p);
        if let Some(press) = s.press {
            if press.pointer != e.pointer_id() {
                return false;
            }
            drop(s);
            return move_press(state, press, p);
        }
        match s.pan {
            Some(pan) if pan.pointer == e.pointer_id() => {
                let bounds = s.bounds;
                s.camera.pan_by([p[0] - pan.last[0], p[1] - pan.last[1]]);
                s.camera.clamp_to(bounds);
                let moved = pan.moved || (p[0] - pan.start[0]).hypot(p[1] - pan.start[1]) >= DRAG_THRESHOLD_PX;
                s.pan = Some(Pan { last: p, moved, ..pan });
                true
            }
            _ => {
                let hit = s.pick(p);
                drop(s);
                set_hover(state, hit)
            }
        }
    })?;
    on_shared(canvas, "pointerleave", state, |state, _: PointerEvent| {
        let mut s = state.borrow_mut();
        s.pointer = None;
        // A held node stays lit wherever the pointer goes.
        if s.press.is_some() {
            return false;
        }
        drop(s);
        set_hover(state, None)
    })?;
    // `lostpointercapture` covers a release that never arrives as `pointerup`.
    for end in ["pointerup", "pointercancel", "lostpointercapture"] {
        on_shared(canvas, end, state, |state, e: PointerEvent| {
            let click = {
                let mut s = state.borrow_mut();
                if let Some(pan) = s.pan.filter(|pan| pan.pointer == e.pointer_id()) {
                    s.pan = None;
                    // A press that never moved is a click: on an arrow it
                    // frames the arrow, on empty canvas it clears the pin.
                    if e.type_() != "pointerup" || pan.moved {
                        return false;
                    }
                    Some(pan.edge.map_or(Click::Empty, Click::Edge))
                } else {
                    let Some(press) = s.press.filter(|press| press.pointer == e.pointer_id()) else { return false };
                    s.press = None;
                    if press.dragging {
                        s.layout.drag_end();
                        s.settle_for_reduced_motion();
                        persistence::save(&s.graph, &s.layout.changed_anchors());
                        s.saved.set(true);
                        s.set_cursor("pointer");
                        return true;
                    }
                    // A click on a node opens it; a cancelled press does nothing.
                    (e.type_() == "pointerup").then_some(Click::Node(press.node))
                }
            };
            // After the borrow: these take the state themselves.
            match click {
                Some(Click::Node(node)) => nav::open_node(state, node),
                Some(Click::Edge(edge)) => nav::frame_edge(state, edge),
                Some(Click::Empty) => pin_edge(state, None),
                None => {}
            }
            false
        })?;
    }
    on(canvas, "wheel", state, |s, e: WheelEvent| {
        e.prevent_default(); // no page zoom or scroll
        if s.modal {
            return false;
        }
        let line = match e.delta_mode() {
            WheelEvent::DOM_DELTA_LINE => 16.0,
            WheelEvent::DOM_DELTA_PAGE => s.viewport()[1],
            _ => 1.0,
        };
        s.tooltip.set(None);
        s.fly = None;
        let speed = if e.ctrl_key() { PINCH_ZOOM } else { WHEEL_ZOOM };
        let factor = (-(e.delta_y() as f32) * line * speed).exp();
        // Command-scroll isn't a zoom: it compresses the timeline (scrolling
        // up stretches it back), keeping the date under the pointer in place.
        if e.meta_key() && s.layout.timeline().is_some() {
            let to = (s.layout.time_scale() * f64::from(factor)).clamp(TIME_SCALE_MIN, 1.0);
            s.apply_time_scale(to, Some(e.offset_x() as f32));
            return true;
        }
        let viewport = s.viewport();
        let at = [e.offset_x() as f32, e.offset_y() as f32];
        s.camera.zoom_at(at, factor, viewport);
        s.camera.clamp_to(s.bounds);
        // A held node stays under the pointer.
        if s.press.is_some_and(|press| press.dragging) {
            let world = s.world_at(at);
            s.layout.drag_move(world);
        }
        true
    })?;
    Ok(())
}

/// The pointer holding a node moved to `p`: starts the drag once it is past
/// the threshold, then moves the node. Returns whether to redraw.
fn move_press(state: &Shared, press: Press, p: [f32; 2]) -> bool {
    let starting = !press.dragging;
    if starting {
        if (p[0] - press.start[0]).hypot(p[1] - press.start[1]) < DRAG_THRESHOLD_PX {
            return false;
        }
        set_hover(state, Some(Hit::Node(press.node)));
    }
    let mut s = state.borrow_mut();
    if starting {
        s.press = Some(Press { dragging: true, ..press });
        let grab = s.world_at(press.start);
        s.layout.drag_start(press.node, grab);
        s.set_cursor("grabbing");
    }
    let world = s.world_at(p);
    s.layout.drag_move(world);
    true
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
    refocus(&mut s);
    s.set_cursor(if hit.is_some() { "pointer" } else { "" });

    if hit.is_some() {
        let generation = s.hover_generation;
        let state = state.clone();
        let show = Closure::once_into_js(move || {
            let s = state.borrow();
            if s.hover_generation != generation || s.pan.is_some() || s.press.is_some() {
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

/// Restyles the scene for what is lit: what the pointer is over, else the
/// pinned arrow.
fn refocus(s: &mut CanvasState) {
    let focus = s.hovered.or(s.highlight.map(Hit::Node)).or(s.pinned.map(Hit::Edge));
    let CanvasState { scene, renderer, .. } = s;
    scene::apply_hover(scene, focus);
    if let Some(renderer) = renderer {
        renderer.set_scene(scene);
    }
}

/// Pins an arrow (`Some`): it stays highlighted, with its label shown, until
/// something else is clicked. `None` unpins.
pub(crate) fn pin_edge(state: &Shared, edge: Option<usize>) {
    {
        let mut s = state.borrow_mut();
        if s.pinned == edge {
            return;
        }
        s.pinned = edge;
        refocus(&mut s);
    }
    request_redraw(state);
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
        // The pinned arrow already shows its label.
        Hit::Edge(i) if s.pinned == Some(i) => None,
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

/// The overlay opened or closed: the canvas stops or resumes taking input.
/// Opening clears the hover lighting, the tooltip and any press.
pub(crate) fn set_modal(state: &Shared, modal: bool) {
    if modal {
        set_hover(state, None);
    }
    {
        let mut s = state.borrow_mut();
        s.modal = modal;
        if modal {
            s.press = None;
            s.pan = None;
            s.fly = None;
            s.pinned = None;
            s.highlight = None;
            s.pinned_label.set(None);
            s.tooltip.set(None);
            refocus(&mut s);
        }
    }
    request_redraw(state);
}

/// Flies the camera to `to` ([`Flight`]), taking at most `cap_ms` if given.
/// With reduced motion it jumps instead.
pub(crate) fn fly_to(state: &Shared, to: Camera, cap_ms: Option<f64>) {
    {
        let mut s = state.borrow_mut();
        if prefers_reduced_motion() {
            s.camera = to;
            s.fly = None;
        } else {
            let flight = Flight::new(s.camera, to, s.viewport()[0]);
            let duration = cap_ms.map_or(flight.duration_ms(), |cap| flight.duration_ms().min(cap));
            s.fly = Some(Fly { flight: Path::Flight(flight), started: None, duration });
        }
    }
    request_redraw(state);
}

/// Pans the camera to `to` at constant zoom, taking `PAN_MS`. With reduced
/// motion it jumps instead.
pub(crate) fn pan_to(state: &Shared, to: Camera) {
    {
        let mut s = state.borrow_mut();
        if prefers_reduced_motion() {
            s.camera = to;
            s.fly = None;
        } else {
            s.fly = Some(Fly { flight: Path::Pan { from: s.camera, to }, started: None, duration: PAN_MS });
        }
    }
    request_redraw(state);
}

/// Sets what the sidebar's filters grey: restyles the scene and redraws.
pub(crate) fn set_filter(state: &Shared, filter: Filter) {
    {
        let mut s = state.borrow_mut();
        let CanvasState { graph, scene, renderer, .. } = &mut *s;
        filter.apply(graph, scene);
        if let Some(renderer) = renderer {
            renderer.set_scene(scene);
        }
        s.filter = filter;
    }
    request_redraw(state);
}

/// Compacts the timeline's horizontal scale to `factor` (1 is the automatic
/// scale) from the sidebar's slider: the camera keeps looking at the same date.
pub(crate) fn set_time_scale(state: &Shared, factor: f64) {
    state.borrow_mut().apply_time_scale(factor, None);
    request_redraw(state);
}

impl CanvasState {
    /// Lays the graph out again with the timeline's horizontal scale at
    /// `factor`: dated nodes closer together, the reader's saved positions
    /// put back, the camera at the same zoom. The date under `anchor` (a
    /// pointer x in CSS pixels; the middle of the view if `None`) stays at the
    /// same place on screen. Does nothing in a graph with no timeline.
    pub(crate) fn apply_time_scale(&mut self, factor: f64, anchor: Option<f32>) {
        let Some(old) = self.layout.timeline() else { return };
        let mut layout = LayoutState::with_time_scale(&self.graph, factor);
        if let Some(saved) = persistence::load(&self.graph) {
            layout.restore(&saved);
        }
        let Some(new) = layout.timeline() else { return };
        let viewport = self.viewport();
        let at = anchor.map_or(self.camera.center[0], |x| self.camera.screen_to_world([x, 0.0], viewport)[0]);
        let moved = new.x_of_day(old.day_of_x(at));
        self.camera.center[0] += moved - at;
        self.time_scale.set(f64::from(layout.time_scale()));
        self.layout = layout;
        self.last_step = None;
        self.press = None;
        self.fly = None;
        let mut scene = scene::build(&self.graph, &self.layout);
        self.filter.apply(&self.graph, &mut scene);
        self.picker = Picker::new(&scene);
        self.picker_stale = false;
        self.bounds = scene.bounds().unwrap_or(self.bounds);
        self.scene = scene;
        let bounds = self.bounds;
        self.camera.clamp_to(bounds);
        self.tooltip.set(None);
        refocus(self);
    }
}

/// Lights a node for the sidebar's index (`None` lets go). With `reveal`, a
/// node that isn't fully in view is also panned into it ([`nav::reveal_camera`]).
pub(crate) fn highlight(state: &Shared, node: Option<usize>, reveal: bool) {
    let target = {
        let mut s = state.borrow_mut();
        if s.modal && node.is_some() {
            return;
        }
        s.highlight = node;
        refocus(&mut s);
        node.filter(|_| reveal).and_then(|node| {
            let inset = nav::reveal_inset(s.layout.timeline().is_some());
            let mut to = nav::reveal_camera(s.camera, s.viewport(), s.scene.nodes[node].rect(), inset)?;
            to.clamp_to(s.bounds);
            (to != s.camera).then_some(to)
        })
    };
    if let Some(to) = target {
        pan_to(state, to);
    }
    request_redraw(state);
}

/// Stops any flight where it is: whoever sets the camera next owns it.
pub(crate) fn cancel_fly(state: &Shared) {
    state.borrow_mut().fly = None;
}

/// Whether the reader asked the system for less motion.
pub(crate) fn prefers_reduced_motion() -> bool {
    window()
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|query| query.matches())
}

/// Draws a frame now, for the overlay's transition, which sets the camera and
/// the panel in the same animation frame.
pub(crate) fn draw_now(state: &Shared, timestamp: f64) {
    draw(&mut state.borrow_mut(), timestamp);
}

/// Schedules one frame, unless one is already pending. Nothing is drawn
/// while nothing changes; while the layout is awake or the camera is flying,
/// each frame schedules the next.
fn request_redraw(state: &Shared) {
    if std::mem::replace(&mut state.borrow_mut().frame_pending, true) {
        return;
    }
    let state = state.clone();
    let frame = Closure::once_into_js(move |timestamp: f64| {
        let awake = {
            let mut s = state.borrow_mut();
            s.frame_pending = false;
            draw(&mut s, timestamp);
            !s.layout.is_asleep() || s.fly.is_some()
        };
        if awake {
            request_redraw(&state);
        }
    });
    window()
        .request_animation_frame(frame.unchecked_ref())
        .expect("requestAnimationFrame");
}

/// Draws the frame at `timestamp`, stepping the layout first.
fn draw(s: &mut CanvasState, timestamp: f64) {
    let started = now();
    s.advance(timestamp);
    s.step_fly(timestamp);
    let ticks = match s.layout.timeline() {
        Some(t) => ruler::ticks(&t, &s.camera, s.viewport()),
        None => Vec::new(),
    };
    let gridlines = ruler::gridlines(&ticks);
    if s.ruler.with_untracked(|old| *old != ticks) {
        s.ruler.set(ticks);
    }
    let label = s.pinned_tip();
    if s.pinned_label.with_untracked(|old| *old != label) {
        s.pinned_label.set(label);
    }
    let CanvasState { renderer, camera, .. } = s;
    let Some(renderer) = renderer else { return };
    renderer.render(camera, &gridlines);
    s.frames += 1;
    let work = now() - started;
    if let Some(stats) = &mut s.stats {
        stats.record(timestamp, work);
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    const VP: [f32; 2] = [1280.0, 800.0];

    fn bounds(w: f32, h: f32) -> Rect {
        Rect { min: [0.0, 0.0], max: [w, h] }
    }

    #[test]
    fn a_root_is_centered_at_the_scale_that_fits_the_graph() {
        let root = [150.0, 40.0];
        // A graph that fits at 0.59: the view is centered on the root, not the graph.
        let cam = initial_camera(bounds(2000.0, 400.0), VP, Some(root));
        assert_eq!(cam.center, root);
        assert!((cam.scale - (1280.0 - 2.0 * FIT_PADDING_PX) / 2000.0).abs() < 1e-5, "{}", cam.scale);
        // A tiny graph isn't zoomed in past INITIAL_SCALE_MAX; a huge one not out past INITIAL_SCALE_MIN.
        assert_eq!(initial_camera(bounds(100.0, 50.0), VP, Some(root)).scale, INITIAL_SCALE_MAX);
        assert_eq!(initial_camera(bounds(20_000.0, 800.0), VP, Some(root)), Camera { center: root, scale: INITIAL_SCALE_MIN });
    }

    #[test]
    fn without_a_root_the_whole_graph_is_shown_if_it_is_readable() {
        let cam = initial_camera(bounds(1000.0, 400.0), VP, None);
        assert_eq!(cam, Camera::fit(bounds(1000.0, 400.0), VP, FIT_PADDING_PX));
        // Too large to read: a readable scale on the middle.
        let big = initial_camera(bounds(20_000.0, 800.0), VP, None);
        assert_eq!(big, Camera { center: [10_000.0, 400.0], scale: INITIAL_SCALE_MIN });
    }
}
