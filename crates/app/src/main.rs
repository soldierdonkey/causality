//! The web app. See `docs/features/app-shell.md`.

mod canvas;
mod dive;
mod filters;
mod landing;
mod load;
mod markdown;
mod nav;
mod node_index;
mod overlay;
mod panel;
mod persistence;
mod router;
mod ruler;
mod scene;
mod sidebar;
#[cfg(feature = "test-hooks")]
mod test_hooks;
mod tooltip;

use cg_content_model::GraphIndexEntry;
use leptos::html::Canvas;
use leptos::prelude::*;
use router::Route;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::HtmlCanvasElement;

use crate::filters::Filter;

/// Where the watermark links to.
const PROJECT_URL: &str = "https://github.com/soldierdonkey/causality";

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}

/// What the page shows and drives, shared by `App` and `boot`.
#[derive(Clone)]
struct Page {
    /// The landing page's graphs, when the URL asks for it.
    landing: RwSignal<Option<Vec<GraphIndexEntry>>>,
    side: RwSignal<Option<sidebar::SidebarData>>,
    error: RwSignal<Option<String>>,
    notice: RwSignal<Option<String>>,
    /// The timeline's compaction, shared by the slider and Command-scroll.
    time_scale: RwSignal<f64>,
    tip: RwSignal<Option<tooltip::Tip>>,
    pinned_label: RwSignal<Option<tooltip::Tip>>,
    ticks: RwSignal<Vec<ruler::Tick>>,
    saved: RwSignal<bool>,
    fps: Option<RwSignal<String>>,
    overlay: overlay::Handle,
    /// The canvas state lives on this thread, so it is stored locally.
    state: StoredValue<Option<canvas::Shared>, LocalStorage>,
}

#[component]
fn App() -> impl IntoView {
    let canvas_ref = NodeRef::<Canvas>::new();
    let download = RwSignal::new(None::<Result<persistence::Downloaded, String>>);
    let open = RwSignal::new(sidebar::load_open());
    let filter = RwSignal::new(Filter::default());
    let page = Page {
        landing: RwSignal::new(None),
        side: RwSignal::new(None),
        error: RwSignal::new(None),
        notice: RwSignal::new(None),
        time_scale: RwSignal::new(1.0),
        tip: RwSignal::new(None),
        pinned_label: RwSignal::new(None),
        ticks: RwSignal::new(Vec::new()),
        saved: RwSignal::new(false),
        fps: load::debug().then(|| RwSignal::new(String::new())),
        overlay: overlay::Handle::new(),
        state: StoredValue::new_local(None),
    };
    let booting = page.clone();
    canvas_ref.on_load(move |canvas| {
        let page = booting.clone();
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(e) = boot(canvas, &page).await {
                page.error.set(Some(e));
            }
        });
    });

    let state = page.state;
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
    let actions = sidebar::Actions { state };
    let time_scale = page.time_scale;
    let Page { landing, side, error, notice, tip, pinned_label, ticks, saved, fps, overlay, .. } = page;

    view! {
        <div
            class="app"
            class:hidden=move || landing.with(|l| l.is_some())
            data-sidebar=move || if side.with(|s| s.is_some()) && open.get() { "open" } else { "closed" }
        >
            {move || side.get().map(|data| view! { <sidebar::Sidebar data=data open=open filter=filter time_scale=time_scale actions=actions /> })}
            <div class="canvas-area" tabindex="-1">
                <canvas node_ref=canvas_ref class="graph-canvas" aria-hidden="true"></canvas>
                <ruler::Ruler ticks=ticks />
                <persistence::Toolbar saved=saved on_reset=on_reset on_download=on_download />
                <tooltip::Tooltip tip=tip />
                <tooltip::PinnedLabel tip=pinned_label />
                {move || side.with(|s| s.as_ref().is_some_and(|d| d.graph.overview.watermark)).then(|| view! {
                    <p class="watermark">
                        <a href=PROJECT_URL target="_blank" rel="noopener noreferrer">"Made with Causality."</a>
                    </p>
                })}
                {move || notice.get().map(|text| view! {
                    <div class="notice" role="status">
                        <span>{text}</span>
                        <button type="button" on:click=move |_| notice.set(None)>"Dismiss"</button>
                    </div>
                })}
            </div>
            <overlay::Overlay handle=overlay />
        </div>
        <persistence::UploadDialog result=download />
        {move || landing.get().map(|graphs| view! { <landing::Landing graphs=graphs /> })}
        {fps.map(|fps| view! { <output class="fps" aria-live="off">{move || fps.get()}</output> })}
        {move || error.get().map(|e| view! {
            <p class="canvas-error" role="alert">"The graph can't be shown: " {e}</p>
        })}
    }
}

/// Starts the page for the URL: the landing page, or a graph on the canvas
/// (with a node open, if the URL names one).
async fn boot(canvas: HtmlCanvasElement, page: &Page) -> Result<(), String> {
    let index = load::load_index().await?;
    let listed = landing::listed(&index, load::debug());
    let mut route = router::current();
    // One graph is nothing to choose from: go to it, without a history entry of its own.
    if route == Route::Landing && listed.len() == 1 {
        router::replace(&listed[0].id, None);
        route = router::current();
    }
    let Route::Graph { graph: id, node } = route else {
        page.landing.set(Some(listed));
        return router::reload_on_change();
    };
    let graph = load::load_graph(&index, &id).await?;
    page.side.set(Some(sidebar::data(&graph, listed.len() > 1)));
    // Let the page lay out the sidebar before the canvas is measured.
    sleep_0().await;
    let overlays = canvas::Overlays {
        overlay: page.overlay.clone(),
        notice: page.notice,
        time_scale: page.time_scale,
        tooltip: page.tip,
        pinned_label: page.pinned_label,
        ruler: page.ticks,
        saved: page.saved,
        fps: page.fps,
    };
    let state = canvas::start(canvas, graph, overlays, node.as_deref()).await?;
    router::install(&state)?;
    page.state.set_value(Some(state.clone()));
    // A deep link opens its node now.
    router::reconcile(&state);
    Ok(())
}

/// Waits for the browser's next turn, after the DOM updates queued so far.
async fn sleep_0() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback(resolve.unchecked_ref());
        }
    });
    let _ = JsFuture::from(promise).await;
}
