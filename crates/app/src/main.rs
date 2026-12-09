//! The web app. See `docs/features/app-shell.md`.

mod canvas;
mod load;
mod ruler;
mod scene;
#[cfg(feature = "test-hooks")]
mod test_hooks;
mod tooltip;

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
    let tip = RwSignal::new(None::<tooltip::Tip>);
    let ticks = RwSignal::new(Vec::<ruler::Tick>::new());
    let fps = load::debug().then(|| RwSignal::new(String::new()));
    canvas_ref.on_load(move |canvas| {
        wasm_bindgen_futures::spawn_local(async move {
            let result = match load::load_graph().await {
                Ok(graph) => canvas::start(canvas, graph, canvas::Overlays { tooltip: tip, ruler: ticks, fps }).await,
                Err(e) => Err(e),
            };
            if let Err(e) = result {
                error.set(Some(e));
            }
        });
    });

    view! {
        <canvas node_ref=canvas_ref class="graph-canvas" aria-hidden="true"></canvas>
        <ruler::Ruler ticks=ticks />
        <tooltip::Tooltip tip=tip />
        {fps.map(|fps| view! { <output class="fps" aria-live="off">{move || fps.get()}</output> })}
        {move || error.get().map(|e| view! {
            <p class="canvas-error" role="alert">"The graph can't be shown: " {e}</p>
        })}
    }
}
