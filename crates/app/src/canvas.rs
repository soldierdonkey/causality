//! The canvas: sizes it to the window, owns the renderer and the graph's
//! layout, and redraws only when something changed (`request_redraw`).
//! See `docs/features/app-shell.md`.

use std::cell::RefCell;
use std::rc::Rc;

use cg_content_model::Graph;
use cg_layout::LayoutState;
use cg_renderer::{Camera, Renderer, Scene};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::HtmlCanvasElement;

use crate::scene;

struct CanvasState {
    canvas: HtmlCanvasElement,
    renderer: Renderer,
    #[allow(dead_code)] // read by hover and picking
    graph: Graph,
    #[allow(dead_code)] // read by the ruler
    layout: LayoutState,
    #[allow(dead_code)] // read by picking
    scene: Scene,
    camera: Camera,
    /// A frame is already scheduled with `requestAnimationFrame`.
    frame_pending: bool,
}

/// Sets up the renderer on `canvas`, places `graph`, and draws the first frame.
pub async fn start(canvas: HtmlCanvasElement, graph: Graph) -> Result<(), String> {
    let (width, height, ratio) = fit_to_window(&canvas);
    let mut renderer = Renderer::new(surface_target(&canvas)?, width, height, ratio)
        .await
        .map_err(|e| e.to_string())?;
    let layout = LayoutState::new(&graph);
    let scene = scene::build(&graph, &layout);
    renderer.set_scene(&scene);
    let camera = Camera {
        center: scene.bounds().map_or([0.0, 0.0], |b| b.center()),
        scale: 1.0,
    };
    let state = Rc::new(RefCell::new(CanvasState {
        canvas,
        renderer,
        graph,
        layout,
        scene,
        camera,
        frame_pending: false,
    }));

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

/// Schedules one frame, unless one is already pending. Nothing is drawn
/// while nothing changes.
fn request_redraw(state: &Rc<RefCell<CanvasState>>) {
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
