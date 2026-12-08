//! The web app. See `docs/features/app-shell.md`.
//!
//! M0: mounts a full-window canvas and draws one node box.

mod canvas;

use leptos::html::Canvas;
use leptos::prelude::*;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    let canvas_ref = NodeRef::<Canvas>::new();
    let error = RwSignal::new(None::<String>);
    canvas_ref.on_load(move |canvas| {
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(e) = canvas::start(canvas).await {
                error.set(Some(e));
            }
        });
    });

    view! {
        <canvas node_ref=canvas_ref class="graph-canvas" aria-hidden="true"></canvas>
        {move || error.get().map(|e| view! {
            <p class="canvas-error" role="alert">"The graph can't be drawn in this browser: " {e}</p>
        })}
    }
}
