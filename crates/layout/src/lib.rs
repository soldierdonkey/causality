//! Turns a `Graph` into node positions and keeps them moving.
//!
//! Empty until M3, apart from the grid sizes. See `docs/features/layout.md`.

/// Width of one grid cell, in world units.
pub const CELL_W: f32 = 40.0;
/// Height of one grid cell, in world units.
pub const CELL_H: f32 = 28.0;
/// Width of a node box, in world units (4 cells).
pub const NODE_W: f32 = 4.0 * CELL_W;
/// Height of a node box, in world units (2 cells).
pub const NODE_H: f32 = 2.0 * CELL_H;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_is_four_by_two_cells() {
        assert_eq!((NODE_W, NODE_H), (160.0, 56.0));
    }
}
