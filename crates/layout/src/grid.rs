//! The invisible grid: converting between cells and world units, footprint
//! overlap, and the nearest free cell.
//!
//! A position is the **center** of a box. Cell (column, row) is the point
//! (column × `CELL_W`, row × `CELL_H`).

use cg_content_model::Position;

use crate::{CELL_H, CELL_W, NODE_H, NODE_W};

/// Footprints closer than this to touching count as touching, not overlapping.
const EPSILON: f32 = 1e-3;

/// The column nearest to world `x`.
pub fn col_of(x: f32) -> i64 {
    (x / CELL_W).round() as i64
}

/// The row nearest to world `y`.
pub fn row_of(y: f32) -> i64 {
    (y / CELL_H).round() as i64
}

/// World x of a column.
pub fn x_of_col(col: i64) -> f32 {
    col as f32 * CELL_W
}

/// World y of a row.
pub fn y_of_row(row: i64) -> f32 {
    row as f32 * CELL_H
}

/// An anchor as the position an author would write: `{ y }` if `x_locked`
/// (the date decides x), else `{ x, y }`.
pub(crate) fn cell_position(anchor: [f32; 2], x_locked: bool) -> Position {
    Position { x: (!x_locked).then(|| col_of(anchor[0])), y: row_of(anchor[1]) }
}

/// Whether the footprints of boxes centered at `a` and `b` overlap. Boxes
/// that only touch don't.
pub fn overlaps(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < NODE_W - EPSILON && (a[1] - b[1]).abs() < NODE_H - EPSILON
}

/// The free anchor nearest to `from`, searching outward breadth-first over
/// the grid: first every cell one step away, then two steps, and so on.
/// Within one ring the closest in world units wins, then down before up.
///
/// With `x_locked`, only rows are searched and x stays exactly `from[0]`.
/// Otherwise `from[0]` is snapped to a column. `is_free` must be true
/// somewhere far enough out, which it is for any finite set of boxes.
pub(crate) fn nearest_free(from: [f32; 2], x_locked: bool, is_free: impl Fn([f32; 2]) -> bool) -> [f32; 2] {
    let x = if x_locked { from[0] } else { x_of_col(col_of(from[0])) };
    let row = row_of(from[1]);
    let distance = |p: [f32; 2]| (p[0] - from[0]).powi(2) + (p[1] - from[1]).powi(2);
    for ring in 0i64.. {
        let columns = if x_locked { 0 } else { ring };
        let mut best: Option<[f32; 2]> = None;
        for dc in -columns..=columns {
            let dr = ring - dc.abs();
            for dr in [dr, -dr] {
                let p = [x + dc as f32 * CELL_W, y_of_row(row.saturating_add(dr))];
                if best.is_none_or(|b| distance(p) < distance(b)) && is_free(p) {
                    best = Some(p);
                }
            }
        }
        if let Some(p) = best {
            return p;
        }
    }
    unreachable!("the grid is unbounded")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_round_trip() {
        assert_eq!((col_of(x_of_col(-7)), row_of(y_of_row(4))), (-7, 4));
        assert_eq!((col_of(61.0), row_of(-15.0)), (2, -1));
        assert_eq!(cell_position([80.0, 56.0], false), Position { x: Some(2), y: 2 });
        assert_eq!(cell_position([81.5, 56.0], true), Position { x: None, y: 2 });
    }

    #[test]
    fn touching_boxes_do_not_overlap() {
        // Rows 4 and 6 are one box height apart; columns 0 and 4 one width.
        assert!(!overlaps([0.0, y_of_row(4)], [0.0, y_of_row(6)]));
        assert!(!overlaps([0.0, 0.0], [x_of_col(4), 0.0]));
        assert!(overlaps([0.0, y_of_row(4)], [0.0, y_of_row(5)]));
        assert!(overlaps([0.0, 0.0], [159.0, 55.0]));
    }

    #[test]
    fn nearest_free_is_breadth_first() {
        let taken = [[0.0, 0.0]];
        let free = |p| !taken.iter().any(|&t| overlaps(p, t));
        // Already free: the cell itself.
        assert_eq!(nearest_free([400.0, 0.0], false, free), [400.0, 0.0]);
        // Two rows down is two steps; four columns would be four.
        assert_eq!(nearest_free([0.0, 0.0], false, free), [0.0, y_of_row(2)]);
        // One row off center: the near side wins.
        assert_eq!(nearest_free([0.0, y_of_row(-1)], false, free), [0.0, y_of_row(-2)]);
    }

    #[test]
    fn a_locked_x_is_kept_exactly() {
        let taken = [[12.3, 0.0], [12.3, 56.0], [12.3, -56.0]];
        let p = nearest_free([12.3, 3.0], true, |p| !taken.iter().any(|&t| overlaps(p, t)));
        assert_eq!(p, [12.3, y_of_row(4)]);
    }
}
