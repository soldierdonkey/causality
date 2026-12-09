//! DOM tooltips over the canvas: a node's full title (only when it was cut
//! short with "…" or the node is a pill) and an edge's label, shown after
//! the pointer rests on it for `TOOLTIP_DELAY_MS`. `canvas.rs` decides what
//! to show; this draws it. See `docs/features/app-shell.md`.

use leptos::prelude::*;

/// How long the pointer must rest on an item before its tooltip appears.
pub const TOOLTIP_DELAY_MS: i32 = 300;
/// Offset of the tooltip from the pointer, in CSS pixels.
const OFFSET: [f32; 2] = [12.0, 18.0];

#[derive(Clone, Debug, PartialEq)]
pub struct Tip {
    pub text: String,
    /// The pointer, in CSS pixels from the canvas's top-left.
    pub at: [f32; 2],
}

#[component]
pub fn Tooltip(tip: RwSignal<Option<Tip>>) -> impl IntoView {
    move || {
        tip.get().map(|t| {
            view! {
                <div
                    class="tooltip"
                    role="tooltip"
                    style:left=format!("{}px", t.at[0] + OFFSET[0])
                    style:top=format!("{}px", t.at[1] + OFFSET[1])
                >
                    {t.text}
                </div>
            }
        })
    }
}

/// The label of the pinned arrow (`canvas::pin_edge`): centered above the
/// arrow's midpoint, until something else is clicked.
#[component]
pub fn PinnedLabel(tip: RwSignal<Option<Tip>>) -> impl IntoView {
    move || {
        tip.get().map(|t| {
            view! {
                <div
                    class="edge-label"
                    role="status"
                    style:left=format!("{}px", t.at[0])
                    style:top=format!("{}px", t.at[1])
                >
                    {t.text}
                </div>
            }
        })
    }
}
