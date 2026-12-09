//! The canvas: sizes it to the window, owns the renderer and the graph's
//! layout, and redraws only when something changed (`request_redraw`).
//! See `docs/features/app-shell.md`.

use std::cell::RefCell;
use std::rc::Rc;

use cg_content_model::Graph;
use cg_layout::LayoutState;
use cg_renderer::{Camera, Rect, Renderer, Scene};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{HtmlCanvasElement, PointerEvent, WheelEvent};

use crate::scene;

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

type Shared = Rc<RefCell<CanvasState>>;

struct CanvasState {
    canvas: HtmlCanvasElement,
    renderer: Renderer,
    #[allow(dead_code)] // read by hover and picking
    graph: Graph,
    #[allow(dead_code)] // read by the ruler
    layout: LayoutState,
    #[allow(dead_code)] // read by picking
    scene: Scene,
    /// Where the camera may go: the graph, so it never scrolls away.
    bounds: Rect,
    camera: Camera,
    /// The pointer that is panning, and its last position in CSS pixels.
    pan: Option<(i32, [f32; 2])>,
    /// A frame is already scheduled with `requestAnimationFrame`.
    frame_pending: bool,
}

impl CanvasState {
    /// The canvas size in CSS pixels.
    fn viewport(&self) -> [f32; 2] {
        [self.canvas.client_width() as f32, self.canvas.client_height() as f32]
    }
}

/// Sets up the renderer on `canvas`, places `graph`, and draws the first frame.
pub async fn start(canvas: HtmlCanvasElement, graph: Graph) -> Result<(), String> {
    load_fonts().await;
    let (width, height, ratio) = fit_to_window(&canvas);
    let text = cg_renderer::platform_text(FONT_FAMILY);
    let mut renderer = Renderer::new(surface_target(&canvas)?, width, height, ratio, text)
        .await
        .map_err(|e| e.to_string())?;
    let layout = LayoutState::new(&graph);
    let scene = scene::build(&graph, &layout);
    renderer.set_scene(&scene);
    let bounds = scene.bounds().unwrap_or(Rect { min: [0.0, 0.0], max: [0.0, 0.0] });
    let viewport = [canvas.client_width() as f32, canvas.client_height() as f32];
    let root = graph.overview.root.as_deref().and_then(|r| graph.nodes.iter().position(|n| n.id == r));
    let camera = initial_camera(bounds, viewport, root.map(|i| scene.nodes[i].center));
    let state = Rc::new(RefCell::new(CanvasState {
        canvas: canvas.clone(),
        renderer,
        graph,
        layout,
        scene,
        bounds,
        camera,
        pan: None,
        frame_pending: false,
    }));
    listen_pointer(&canvas, &state)?;

    let on_resize = {
        let state = state.clone();
        Closure::<dyn FnMut()>::new(move || {
            {
                let mut s = state.borrow_mut();
                let (w, h, r) = fit_to_window(&s.canvas);
                s.renderer.resize(w, h, r);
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
        false
    })?;
    on(canvas, "pointermove", state, |s, e: PointerEvent| {
        let p = [e.offset_x() as f32, e.offset_y() as f32];
        match s.pan {
            Some((id, last)) if id == e.pointer_id() => {
                s.camera.pan_by([p[0] - last[0], p[1] - last[1]]);
                s.camera.clamp_to(s.bounds);
                s.pan = Some((id, p));
                true
            }
            _ => false,
        }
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
        let speed = if e.ctrl_key() { PINCH_ZOOM } else { WHEEL_ZOOM };
        let factor = (-(e.delta_y() as f32) * line * speed).exp();
        let viewport = s.viewport();
        s.camera.zoom_at([e.offset_x() as f32, e.offset_y() as f32], factor, viewport);
        s.camera.clamp_to(s.bounds);
        true
    })?;
    Ok(())
}

/// Adds a listener for the life of the page. `handler` returns whether the
/// frame needs redrawing.
fn on<E: JsCast + 'static>(
    target: &web_sys::EventTarget,
    event: &str,
    state: &Shared,
    handler: impl Fn(&mut CanvasState, E) -> bool + 'static,
) -> Result<(), String> {
    let state = state.clone();
    let closure = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        let redraw = handler(&mut state.borrow_mut(), e.unchecked_into());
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
    let frame = Closure::once_into_js(move || {
        let mut s = state.borrow_mut();
        s.frame_pending = false;
        let CanvasState { renderer, camera, .. } = &mut *s;
        renderer.render(camera);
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
