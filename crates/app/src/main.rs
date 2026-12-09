//! The web app. See `docs/features/app-shell.md`.

mod canvas;
mod dive;
mod load;
mod markdown;
mod nav;
mod overlay;
mod panel;
mod persistence;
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
    let pinned_label = RwSignal::new(None::<tooltip::Tip>);
    let ticks = RwSignal::new(Vec::<ruler::Tick>::new());
    let saved = RwSignal::new(false);
    let download = RwSignal::new(None::<Result<persistence::Downloaded, String>>);
    let overlay = overlay::Handle::new();
    let fps = load::debug().then(|| RwSignal::new(String::new()));
    // The canvas state lives on this thread, so it is stored locally.
    let state = StoredValue::new_local(None::<canvas::Shared>);
    let canvas_overlay = overlay.clone();
    canvas_ref.on_load(move |canvas| {
        wasm_bindgen_futures::spawn_local(async move {
            let result = match load::load_graph().await {
                Ok(graph) => {
                    let overlays = canvas::Overlays { overlay: canvas_overlay, tooltip: tip, pinned_label, ruler: ticks, saved, fps };
                    canvas::start(canvas, graph, overlays).await.map(|s| state.set_value(Some(s)))
                }
                Err(e) => Err(e),
            };
            if let Err(e) = result {
                error.set(Some(e));
            }
        });
    });

    let on_reset = move || {
        if let Some(s) = state.get_value() {
            canvas::reset_layout(&s);
        }
    };

    let on_download = move || {
        if let Some(s) = state.get_value() {
            download.set(Some(canvas::download_layout(&s)));
        }
    };

    view! {
        <canvas node_ref=canvas_ref class="graph-canvas" aria-hidden="true"></canvas>
        <ruler::Ruler ticks=ticks />
        <persistence::Toolbar saved=saved on_reset=on_reset on_download=on_download />
        <persistence::UploadDialog result=download />
        <overlay::Overlay handle=overlay />
        <tooltip::Tooltip tip=tip />
        <tooltip::PinnedLabel tip=pinned_label />
        {fps.map(|fps| view! { <output class="fps" aria-live="off">{move || fps.get()}</output> })}
        {move || error.get().map(|e| view! {
            <p class="canvas-error" role="alert">"The graph can't be shown: " {e}</p>
        })}
    }
}
