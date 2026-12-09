//! Routing. The URL hash is the source of truth: `#/` is the landing page,
//! `#/<graph>` a graph, `#/<graph>/<node>` a graph with that node open.
//! Navigation actions ([`push`]) only set the hash; `hashchange` (Back and
//! Forward included) calls [`reconcile`], which makes the overlay match it.
//! A different graph reloads the page, so nothing needs tearing down.
//! See `docs/features/navigation.md`.

use leptos::prelude::Set;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::canvas::Shared;

/// What the hash asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    /// `#/`, or no hash: the list of graphs.
    Landing,
    Graph { graph: String, node: Option<String> },
}

/// The route a hash spells. Ids are percent-decoded; a query after the path is ignored.
pub fn parse(hash: &str) -> Route {
    let path = hash.strip_prefix('#').and_then(|h| h.strip_prefix('/')).unwrap_or("");
    let mut parts = path.split('/').map(|p| p.split('?').next().unwrap_or(""));
    match parts.next() {
        Some(graph) if !graph.is_empty() => {
            let node = parts.next().filter(|n| !n.is_empty()).map(decode);
            Route::Graph { graph: decode(graph), node }
        }
        _ => Route::Landing,
    }
}

/// The hash for a graph, with a node open if one is given.
pub fn hash(graph: &str, node: Option<&str>) -> String {
    match node {
        Some(node) => format!("#/{}/{}", encode(graph), encode(node)),
        None => format!("#/{}", encode(graph)),
    }
}

/// What the URL asks for now.
pub fn current() -> Route {
    parse(&window().location().hash().unwrap_or_default())
}

/// Goes to a graph (with a node open, or not) as a new history entry, so
/// Back returns to where the reader was. Setting the hash it already has
/// changes nothing.
pub fn push(graph: &str, node: Option<&str>) {
    let _ = window().location().set_hash(&hash(graph, node));
}

/// Changes the URL without a history entry and without a `hashchange`.
pub fn replace(graph: &str, node: Option<&str>) {
    if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&hash(graph, node)));
    }
}

/// Starts listening to the hash. Call once, after the canvas is up, and then
/// [`reconcile`] to open a deep link.
pub(crate) fn install(state: &Shared) -> Result<(), String> {
    let state = state.clone();
    let on_change = Closure::<dyn FnMut()>::new(move || reconcile(&state));
    window()
        .add_event_listener_with_callback("hashchange", on_change.as_ref().unchecked_ref())
        .map_err(|e| format!("{e:?}"))?;
    on_change.forget(); // lives as long as the page
    Ok(())
}

/// For the landing page, which has no graph to keep: any change of the hash
/// (a click on a graph's link) reloads the page, which then starts on that route.
pub(crate) fn reload_on_change() -> Result<(), String> {
    let on_change = Closure::<dyn FnMut()>::new(|| {
        let _ = window().location().reload();
    });
    window()
        .add_event_listener_with_callback("hashchange", on_change.as_ref().unchecked_ref())
        .map_err(|e| format!("{e:?}"))?;
    on_change.forget(); // lives as long as the page
    Ok(())
}

/// Makes the page match the hash: another graph (or the landing page)
/// reloads; a node opens the overlay on it (or hops to it); no node closes
/// it; an unknown node closes it and says so. Called when the hash changes,
/// and when the overlay finishes a transition, since a change that arrives
/// during one waits for it. Does nothing when the page already matches.
pub(crate) fn reconcile(state: &Shared) {
    enum Want {
        Reload,
        Closed,
        Open(usize),
        Unknown(String),
    }
    let (overlay, notice, want) = {
        let s = state.borrow();
        let want = match current() {
            Route::Graph { graph, node } if graph == s.graph.id => match node {
                None => Want::Closed,
                Some(id) => match s.graph.nodes.iter().position(|n| n.id == id) {
                    Some(node) => Want::Open(node),
                    None => Want::Unknown(id),
                },
            },
            _ => Want::Reload,
        };
        (s.overlay.clone(), s.notice, want)
    };
    match want {
        // Another graph, or the landing page: start over.
        Want::Reload => {
            let _ = window().location().reload();
        }
        Want::Closed => {
            notice.set(None);
            overlay.close();
        }
        Want::Open(node) => {
            notice.set(None);
            overlay.open(node);
        }
        Want::Unknown(id) => {
            notice.set(Some(format!("There is no event called “{id}” in this graph.")));
            overlay.close();
        }
    }
}

/// The overlay was closed by the browser (not by us): the URL follows, quietly.
pub(crate) fn closed_by_browser(state: &Shared) {
    let graph = state.borrow().graph.id.clone();
    replace(&graph, None);
}

fn window() -> web_sys::Window {
    web_sys::window().expect("no window")
}

/// Percent-encodes everything but unreserved characters.
pub fn encode(s: &str) -> String {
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

pub fn decode(s: &str) -> String {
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

    fn graph(id: &str, node: Option<&str>) -> Route {
        Route::Graph { graph: id.into(), node: node.map(String::from) }
    }

    #[test]
    fn hash_forms() {
        assert_eq!(parse("#/wwi"), graph("wwi", None));
        assert_eq!(parse("#/wwi/"), graph("wwi", None));
        assert_eq!(parse("#/wwi/treaty-of-versailles"), graph("wwi", Some("treaty-of-versailles")));
        assert_eq!(parse("#/my%20graph/a%2Fb"), graph("my graph", Some("a/b")));
        assert_eq!(parse("#/wwi?x=1"), graph("wwi", None));
        assert_eq!(parse("#/wwi/node?x=1"), graph("wwi", Some("node")));
        for landing in ["#/", "#", "", "#wwi", "#//x"] {
            assert_eq!(parse(landing), Route::Landing, "{landing:?}");
        }
    }

    #[test]
    fn hashes_round_trip() {
        assert_eq!(hash("wwi", None), "#/wwi");
        assert_eq!(hash("wwi", Some("a")), "#/wwi/a");
        for (g, n) in [("my graph", Some("über")), ("_feature-test", None), ("a", Some("x/y?z"))] {
            assert_eq!(parse(&hash(g, n)), graph(g, n));
        }
    }

    #[test]
    fn encode_round_trips() {
        assert_eq!(encode("my graph"), "my%20graph");
        assert_eq!(decode(&encode("über graph")), "über graph");
    }
}
