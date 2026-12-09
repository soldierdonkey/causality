//! Loading a graph: fetch `graphs/index.json`, pick the graph named by the
//! URL hash (`#/<graph>`), else the first visible one, and fetch its bundle.
//! The hash is read once, on load; M6's router replaces this with the same
//! URL shape. See `docs/features/app-shell.md`.

use cg_content_model::{BUNDLE_VERSION, Graph, GraphIndex};
use serde::de::DeserializeOwned;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

/// Where `cg bundle` output is served, relative to the page.
const GRAPHS: &str = "graphs";

pub async fn load_graph() -> Result<Graph, String> {
    let index: GraphIndex = fetch_json(&format!("{GRAPHS}/index.json")).await?;
    let id = choose(&index, hash_graph_id().as_deref())?;
    let graph: Graph = fetch_json(&format!("{GRAPHS}/{}.json", encode(&id))).await?;
    if graph.bundle_version != BUNDLE_VERSION {
        return Err(format!(
            "The graph “{id}” was bundled by a different version of cg (bundle format {}, this app reads {BUNDLE_VERSION}). Run `cg bundle` again.",
            graph.bundle_version
        ));
    }
    Ok(graph)
}

/// The graph to show: the one named in the hash, else the first visible
/// graph, else the first of any (a deploy with only test graphs).
fn choose(index: &GraphIndex, wanted: Option<&str>) -> Result<String, String> {
    if let Some(id) = wanted {
        return index
            .graphs
            .iter()
            .find(|g| g.id == id)
            .map(|g| g.id.clone())
            .ok_or_else(|| format!("There is no graph called “{id}” here."));
    }
    index
        .graphs
        .iter()
        .find(|g| !g.hidden)
        .or(index.graphs.first())
        .map(|g| g.id.clone())
        .ok_or_else(|| "No graphs were bundled. Run `cg bundle`.".to_string())
}

/// `#/<graph>` or `#/<graph>/…` → `<graph>`, percent-decoded.
fn graph_id_from_hash(hash: &str) -> Option<String> {
    let rest = hash.strip_prefix('#')?.strip_prefix('/')?;
    let id = rest.split(['/', '?']).next()?;
    (!id.is_empty()).then(|| decode(id))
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

fn hash_graph_id() -> Option<String> {
    graph_id_from_hash(&web_sys::window()?.location().hash().ok()?)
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

/// Percent-encodes everything but unreserved characters.
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |j: usize| bytes.get(j).and_then(|b| (*b as char).to_digit(16));
        match (bytes[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (b, _, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cg_content_model::GraphIndexEntry;

    fn index(ids: &[(&str, bool)]) -> GraphIndex {
        GraphIndex {
            graphs: ids
                .iter()
                .map(|(id, hidden)| GraphIndexEntry { id: id.to_string(), title: id.to_string(), hidden: *hidden })
                .collect(),
        }
    }

    #[test]
    fn hash_forms() {
        assert_eq!(graph_id_from_hash("#/wwii"), Some("wwii".into()));
        assert_eq!(graph_id_from_hash("#/wwii/node/x"), Some("wwii".into()));
        assert_eq!(graph_id_from_hash("#/my%20graph"), Some("my graph".into()));
        assert_eq!(graph_id_from_hash("#/"), None);
        assert_eq!(graph_id_from_hash(""), None);
        assert_eq!(graph_id_from_hash("#wwii"), None);
    }

    #[test]
    fn debug_flag() {
        assert!(has_debug_flag("?debug"));
        assert!(has_debug_flag("?a=1&debug=1"));
        assert!(!has_debug_flag("?debugger"));
        assert!(!has_debug_flag(""));
    }

    #[test]
    fn choice_prefers_hash_then_first_visible() {
        let i = index(&[("_feature-test", true), ("assignment", false)]);
        assert_eq!(choose(&i, None).unwrap(), "assignment");
        assert_eq!(choose(&i, Some("_feature-test")).unwrap(), "_feature-test");
        assert!(choose(&i, Some("nope")).unwrap_err().contains("nope"));
        assert_eq!(choose(&index(&[("_a", true)]), None).unwrap(), "_a");
        assert!(choose(&index(&[]), None).is_err());
    }

    #[test]
    fn encode_round_trips() {
        assert_eq!(encode("my graph"), "my%20graph");
        assert_eq!(decode(&encode("über graph")), "über graph");
    }
}
