//! Loading: fetch `graphs/index.json` (the graphs that were bundled), then
//! the bundle of the one the URL names (`router.rs` decides which).
//! See `docs/features/app-shell.md`.

use cg_content_model::{BUNDLE_VERSION, Graph, GraphIndex};
use serde::de::DeserializeOwned;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use crate::router::encode;

/// Where `cg bundle` output is served, relative to the page.
const GRAPHS: &str = "graphs";

/// The list of bundled graphs.
pub async fn load_index() -> Result<GraphIndex, String> {
    fetch_json(&format!("{GRAPHS}/index.json")).await
}

/// The bundle of graph `id`, which must be in `index`.
pub async fn load_graph(index: &GraphIndex, id: &str) -> Result<Graph, String> {
    if !index.graphs.iter().any(|g| g.id == id) {
        return Err(format!("There is no graph called “{id}” here."));
    }
    let graph: Graph = fetch_json(&format!("{GRAPHS}/{}.json", encode(id))).await?;
    if graph.bundle_version != BUNDLE_VERSION {
        return Err(format!(
            "The graph “{id}” was bundled by a different version of cg (bundle format {}, this app reads {BUNDLE_VERSION}). Run `cg bundle` again.",
            graph.bundle_version
        ));
    }
    Ok(graph)
}

/// Whether the page was opened with `?debug` (test graphs listed, frame readout shown).
pub fn debug() -> bool {
    web_sys::window()
        .and_then(|w| w.location().search().ok())
        .is_some_and(|q| has_debug_flag(&q))
}

fn has_debug_flag(search: &str) -> bool {
    search.trim_start_matches('?').split('&').any(|kv| kv == "debug" || kv.starts_with("debug="))
}

async fn fetch_json<T: DeserializeOwned>(url: &str) -> Result<T, String> {
    let window = web_sys::window().ok_or("no window")?;
    let failed = |e: wasm_bindgen::JsValue| format!("Couldn't load {url}: {e:?}");
    let response: web_sys::Response =
        JsFuture::from(window.fetch_with_str(url)).await.map_err(failed)?.unchecked_into();
    if !response.ok() {
        return Err(format!("Couldn't load {url} (HTTP {}).", response.status()));
    }
    let text = JsFuture::from(response.text().map_err(failed)?).await.map_err(failed)?;
    let text = text.as_string().unwrap_or_default();
    serde_json::from_str(&text).map_err(|e| format!("{url} isn't a valid bundle: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_flag() {
        assert!(has_debug_flag("?debug"));
        assert!(has_debug_flag("?a=1&debug=1"));
        assert!(!has_debug_flag("?debugger"));
        assert!(!has_debug_flag(""));
    }
}
