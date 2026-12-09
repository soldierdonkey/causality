//! Navigation actions: what a click on an arrow, a node, a link or an arrow
//! button does. Each one updates the state and asks for a camera animation;
//! the animations themselves are in `canvas.rs` (fly-to) and `overlay.rs`
//! (the dive, and the cross-fade between nodes). The URL hash and the
//! browser history arrive with the router in M6. See `docs/features/navigation.md`.

use cg_renderer::Camera;

use crate::canvas::{self, Shared};

/// Space kept around the two nodes when an arrow is framed, in CSS pixels.
/// Wide enough to clear the time ruler.
pub const FRAME_PADDING_PX: f32 = 96.0;

/// Opens a node. With no overlay open, the camera dives into it; with one
/// open, the panel cross-fades to the node while the camera flies to it.
/// Must not be called while the canvas state is borrowed.
pub(crate) fn open_node(state: &Shared, node: usize) {
    let overlay = state.borrow().overlay.clone();
    overlay.open(node);
}

/// Opens a node by its id (a wiki link). An id that isn't in the graph does nothing.
pub(crate) fn open_node_by_id(state: &Shared, id: &str) {
    let node = state.borrow().graph.nodes.iter().position(|n| n.id == id);
    if let Some(node) = node {
        open_node(state, node);
    }
}

/// An arrow was clicked on the canvas: the camera flies to show both of its
/// nodes, and the arrow stays highlighted with its label shown. It doesn't
/// open anything.
pub(crate) fn frame_edge(state: &Shared, edge: usize) {
    let target = {
        let s = state.borrow();
        let Some(e) = s.scene.edges.get(edge) else { return };
        Camera::frame(s.scene.nodes[e.source].rect(), s.scene.nodes[e.target].rect(), s.viewport(), FRAME_PADDING_PX)
    };
    canvas::pin_edge(state, Some(edge));
    canvas::fly_to(state, target, None);
}

/// Closes the overlay, zooming out from the node the reader ended on.
pub(crate) fn close(state: &Shared) {
    let overlay = state.borrow().overlay.clone();
    overlay.close();
}
