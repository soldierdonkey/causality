//! The web app. See `docs/features/app-shell.md`.

mod canvas;
mod load;
mod scene;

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
            let result = match load::load_graph().await {
                Ok(graph) => canvas::start(canvas, graph).await,
                Err(e) => Err(e),
            };
            if let Err(e) = result {
                error.set(Some(e));
            }
        });
    });

    view! {
        <canvas node_ref=canvas_ref class="graph-canvas" aria-hidden="true"></canvas>
        {move || error.get().map(|e| view! {
            <p class="canvas-error" role="alert">"The graph can't be shown: " {e}</p>
        })}
    }
}
