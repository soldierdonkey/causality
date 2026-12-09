//! Navigation actions: what a click on an arrow, a node, a link, an arrow
//! button or an index entry does. Opening and closing a node only set the
//! URL hash; the router (`router.rs`) hears the change and drives the
//! overlay, so the address bar, Back and Forward always agree with what is
//! shown. Arrow clicks and the index's focus pan act on the camera
//! directly. The animations themselves are in `canvas.rs` (fly-to, pan) and
//! `overlay.rs` (the dive, and the cross-fade between nodes).
//! See `docs/features/navigation.md`.

use cg_renderer::{Camera, Rect};

use crate::canvas::{self, Shared};
use crate::router;

/// Space kept around the two nodes when an arrow is framed, in CSS pixels.
/// Wide enough to clear the time ruler.
pub const FRAME_PADDING_PX: f32 = 96.0;

/// How close to the canvas's edges a node may be and still count as in view
/// ([`reveal_camera`]), in CSS pixels, and the extra room at the top for the
/// time ruler in a dated graph.
pub const REVEAL_MARGIN_PX: f32 = 24.0;
pub const RULER_HEIGHT_PX: f32 = 28.0;

/// Opens a node: sets the URL to `#/<graph>/<node>`, and the router opens
/// the overlay (the camera dives into the node; with one open, the panel
/// cross-fades to it while the camera flies there). Must not be called while
/// the canvas state is borrowed.
pub(crate) fn open_node(state: &Shared, node: usize) {
    let (graph, id) = {
        let s = state.borrow();
        (s.graph.id.clone(), s.graph.nodes[node].id.clone())
    };
    router::push(&graph, Some(&id));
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

/// Closes the overlay: sets the URL back to `#/<graph>`, and the router
/// zooms out from the node the reader ended on.
pub(crate) fn close(state: &Shared) {
    let graph = state.borrow().graph.id.clone();
    router::push(&graph, None);
}

/// The room to keep at each edge of the canvas ([`reveal_camera`]): left,
/// top, right, bottom.
pub fn reveal_inset(dated: bool) -> [f32; 4] {
    [REVEAL_MARGIN_PX, REVEAL_MARGIN_PX + if dated { RULER_HEIGHT_PX } else { 0.0 }, REVEAL_MARGIN_PX, REVEAL_MARGIN_PX]
}

/// The camera that brings `node` (world units) fully into view by the
/// shortest pan, at the same zoom, keeping `inset` (left, top, right,
/// bottom, in CSS pixels) clear at the canvas's edges. `None` if it is
/// already in view, so an on-screen node never moves the view. A node
/// bigger than the room is aligned to the left and top.
pub fn reveal_camera(camera: Camera, viewport: [f32; 2], node: Rect, inset: [f32; 4]) -> Option<Camera> {
    let a = camera.world_to_screen(node.min, viewport);
    let b = camera.world_to_screen(node.max, viewport);
    let shift = |lo: f32, hi: f32, near: f32, far: f32, size: f32| {
        if lo < near {
            near - lo
        } else if hi > size - far {
            (size - far - hi).max(near - lo)
        } else {
            0.0
        }
    };
    let dx = shift(a[0], b[0], inset[0], inset[2], viewport[0]);
    let dy = shift(a[1], b[1], inset[1], inset[3], viewport[1]);
    if dx == 0.0 && dy == 0.0 {
        return None;
    }
    // The world slides the other way when the camera does.
    Some(Camera { center: [camera.center[0] - dx / camera.scale, camera.center[1] - dy / camera.scale], scale: camera.scale })
}

#[cfg(test)]
mod tests {
    use super::*;

    const VP: [f32; 2] = [1000.0, 600.0];
    const INSET: [f32; 4] = [24.0, 52.0, 24.0, 24.0];
    fn cam(x: f32, y: f32, scale: f32) -> Camera {
        Camera { center: [x, y], scale }
    }
    fn node(x: f32, y: f32) -> Rect {
        Rect::from_center([x, y], [100.0, 40.0])
    }

    #[test]
    fn a_node_in_view_does_not_move_the_view() {
        assert_eq!(reveal_camera(cam(0.0, 0.0, 1.0), VP, node(100.0, 50.0), INSET), None);
        // Even right at the inset's edge.
        assert_eq!(reveal_camera(cam(0.0, 0.0, 1.0), VP, node(500.0 - 24.0 - 50.0, 0.0), INSET), None);
    }

    #[test]
    fn a_node_off_screen_is_panned_in_by_the_shortest_way() {
        // 1000 px to the right of the center: its right edge ends 24 px from the canvas's.
        let to = reveal_camera(cam(0.0, 0.0, 1.0), VP, node(1000.0, 0.0), INSET).unwrap();
        assert_eq!(to.scale, 1.0);
        assert_eq!(to.center[1], 0.0);
        let right = to.world_to_screen([1050.0, 0.0], VP)[0];
        assert!((right - (1000.0 - 24.0)).abs() < 1e-3, "{right}");

        // Above, in a dated graph: the top edge ends below the ruler.
        let to = reveal_camera(cam(0.0, 0.0, 2.0), VP, node(0.0, -900.0), INSET).unwrap();
        assert_eq!(to.scale, 2.0);
        assert_eq!(to.center[0], 0.0);
        let top = to.world_to_screen([0.0, -920.0], VP)[1];
        assert!((top - 52.0).abs() < 1e-3, "{top}");
    }

    #[test]
    fn a_node_cut_by_an_edge_is_panned_just_enough() {
        // Sticks out 10 px past the left inset (24 px): pans right by 34 - 10... to be fully inside.
        let to = reveal_camera(cam(0.0, 0.0, 1.0), VP, node(-500.0 + 14.0, 0.0), INSET).unwrap();
        let left = to.world_to_screen([-500.0 + 14.0 - 50.0, 0.0], VP)[0];
        assert!((left - 24.0).abs() < 1e-3, "{left}");
        assert_eq!(to.center[1], 0.0);
    }

    #[test]
    fn a_node_too_big_for_the_room_is_aligned_to_the_left_and_top() {
        let big = Rect::from_center([2000.0, 2000.0], [3000.0, 3000.0]);
        let to = reveal_camera(cam(0.0, 0.0, 1.0), VP, big, INSET).unwrap();
        let min = to.world_to_screen(big.min, VP);
        assert!((min[0] - 24.0).abs() < 1e-3 && (min[1] - 52.0).abs() < 1e-3, "{min:?}");
    }

    #[test]
    fn the_inset_leaves_room_for_the_ruler_only_in_a_dated_graph() {
        assert_eq!(reveal_inset(false)[1], REVEAL_MARGIN_PX);
        assert_eq!(reveal_inset(true)[1], REVEAL_MARGIN_PX + RULER_HEIGHT_PX);
    }
}
