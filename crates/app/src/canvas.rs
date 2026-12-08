//! The canvas: sizes it to the window, owns the renderer, and redraws only
//! when something changed (`request_redraw`). See `docs/features/app-shell.md`.

use std::cell::RefCell;
use std::rc::Rc;

use cg_renderer::{Camera, NodeInstance, Renderer, Scene, hex};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::HtmlCanvasElement;

/// Page background, matching `style.css`.
const BACKGROUND: u32 = 0xf7f5f0;

struct CanvasState {
    canvas: HtmlCanvasElement,
    renderer: Renderer,
    scene: Scene,
    camera: Camera,
    /// A frame is already scheduled with `requestAnimationFrame`.
    frame_pending: bool,
}

/// Sets up the renderer on `canvas` and draws the first frame.
pub async fn start(canvas: HtmlCanvasElement) -> Result<(), String> {
    let (width, height, ratio) = fit_to_window(&canvas);
    let renderer = Renderer::new(surface_target(&canvas)?, width, height, ratio)
        .await
        .map_err(|e| e.to_string())?;
    let state = Rc::new(RefCell::new(CanvasState {
        canvas,
        renderer,
        scene: m0_scene(),
        camera: Camera::default(),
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
        let CanvasState { renderer, scene, camera, .. } = &mut *s;
        renderer.render(scene, camera);
    });
    window()
        .request_animation_frame(frame.unchecked_ref())
        .expect("requestAnimationFrame");
}

/// One major-style node box at the world origin, until M2 draws real graphs.
fn m0_scene() -> Scene {
    Scene {
        background: hex(BACKGROUND, 1.0),
        nodes: vec![NodeInstance {
            center: [0.0, 0.0],
            size: [cg_layout::NODE_W, cg_layout::NODE_H],
            fill: hex(0xb03a2e, 1.0),
            border: hex(0x7b241c, 1.0),
            radius: 10.0,
            border_width: 2.0,
            _pad: [0.0; 2],
        }],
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
