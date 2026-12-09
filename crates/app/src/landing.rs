//! The landing page at `#/`: the graphs that were bundled, each a link.
//! Test graphs (`_`-prefixed, `hidden` in `index.json`) are listed only with
//! `?debug`. With exactly one listed graph there is nothing to choose, and
//! `main.rs` goes straight to it. See `docs/features/app-shell.md`.

use cg_content_model::{GraphIndex, GraphIndexEntry};
use leptos::prelude::*;

use crate::router;

/// The graphs the landing page lists: every one with `?debug`, else the ones
/// that aren't test graphs.
pub fn listed(index: &GraphIndex, debug: bool) -> Vec<GraphIndexEntry> {
    index.graphs.iter().filter(|g| debug || !g.hidden).cloned().collect()
}

#[component]
pub fn Landing(graphs: Vec<GraphIndexEntry>) -> impl IntoView {
    let empty = graphs.is_empty();
    view! {
        <main class="landing">
            <h1>"Causal history graphs"</h1>
            {empty.then(|| view! { <p class="landing-empty">"There are no graphs here yet."</p> })}
            <ul class="landing-list">
                {graphs
                    .into_iter()
                    .map(|g| {
                        let href = router::hash(&g.id, None);
                        view! {
                            <li>
                                <a class="landing-link" href=href>{g.title}</a>
                                {g.hidden.then(|| view! { <span class="landing-tag">"test graph"</span> })}
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        </main>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(entries: &[(&str, bool)]) -> GraphIndex {
        GraphIndex {
            graphs: entries
                .iter()
                .map(|(id, hidden)| GraphIndexEntry { id: id.to_string(), title: id.to_string(), hidden: *hidden })
                .collect(),
        }
    }

    #[test]
    fn test_graphs_are_listed_only_with_debug() {
        let i = index(&[("_feature-test", true), ("assignment", false), ("_stress", true)]);
        let ids = |debug| listed(&i, debug).into_iter().map(|g| g.id).collect::<Vec<_>>();
        assert_eq!(ids(false), ["assignment"]);
        assert_eq!(ids(true), ["_feature-test", "assignment", "_stress"]);
        assert!(listed(&index(&[("_a", true)]), false).is_empty());
    }
}
