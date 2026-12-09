//! Keeps dragged positions in the reader's browser (localStorage), and the
//! layout buttons. `canvas.rs` does the moving; this stores and draws.
//! See `docs/features/persistence.md`.

use cg_content_model::{Graph, Position, SAVED_LAYOUT_VERSION, SavedLayout};
use leptos::prelude::*;

/// The localStorage key of a graph's saved layout.
fn key(graph_id: &str) -> String {
    format!("cg:layout:{graph_id}")
}

/// `None` when the browser refuses storage (private windows, blocked cookies).
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// The saved anchors of `graph` as (node index, position), or `None` if
/// nothing is saved for it.
pub fn load(graph: &Graph) -> Option<Vec<(usize, Position)>> {
    let json = storage()?.get_item(&key(&graph.id)).ok()??;
    Some(decode(graph, &json))
}

/// Stores `changed`, the anchors that differ from the ones the graph opened
/// with, replacing what was there.
pub fn save(graph: &Graph, changed: &[(usize, Position)]) {
    let written = storage().is_some_and(|s| s.set_item(&key(&graph.id), &encode(graph, changed)).is_ok());
    if !written {
        web_sys::console::warn_1(&"The layout couldn't be saved in this browser.".into());
    }
}

pub fn clear(graph: &Graph) {
    if let Some(s) = storage() {
        let _ = s.remove_item(&key(&graph.id));
    }
}

/// The saved-layout JSON for some nodes (docs/data-map.md).
pub fn encode(graph: &Graph, anchors: &[(usize, Position)]) -> String {
    let layout = SavedLayout::new(anchors.iter().map(|&(i, p)| (graph.nodes[i].id.clone(), p)));
    serde_json::to_string(&layout).expect("a layout is plain data")
}

/// Ids no longer in the graph are ignored, and so is anything unreadable or
/// of another version.
fn decode(graph: &Graph, json: &str) -> Vec<(usize, Position)> {
    let Ok(layout) = serde_json::from_str::<SavedLayout>(json) else { return Vec::new() };
    if layout.version != SAVED_LAYOUT_VERSION {
        return Vec::new();
    }
    layout
        .anchors
        .iter()
        .filter_map(|(id, &p)| Some((graph.nodes.iter().position(|n| &n.id == id)?, p.into())))
        .collect()
}

/// The layout buttons, top right, shown only while this graph has a saved
/// layout.
#[component]
pub fn Toolbar(saved: RwSignal<bool>, on_reset: impl Fn() + Copy + Send + Sync + 'static) -> impl IntoView {
    view! {
        <Show when=move || saved.get()>
            <div class="layout-toolbar" role="toolbar" aria-label="Layout">
                <button type="button" on:click=move |_| on_reset()>"Reset layout"</button>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph() -> Graph {
        let files = [
            ("overview.md", "---\ntitle: T\n---\n"),
            ("nodes/a.md", "---\ntitle: A\n---\n"),
            ("nodes/b.md", "---\ntitle: B\n---\n"),
        ];
        cg_content_model::parse_graph("g", &files, &[]).0.unwrap()
    }

    #[test]
    fn round_trip_by_node_id() {
        let g = graph();
        let anchors = [(0, Position { x: Some(2), y: 3 }), (1, Position { x: None, y: -4 })];
        assert_eq!(decode(&g, &encode(&g, &anchors)), anchors);
        assert_eq!(key("g"), "cg:layout:g");
    }

    #[test]
    fn stale_and_broken_values_are_ignored() {
        let g = graph();
        let json = r#"{"version":1,"anchors":{"gone":{"y":1},"b":{"y":2}}}"#;
        assert_eq!(decode(&g, json), [(1, Position { x: None, y: 2 })]);
        assert!(decode(&g, r#"{"version":2,"anchors":{"b":{"y":2}}}"#).is_empty());
        assert!(decode(&g, "not json").is_empty());
    }
}
