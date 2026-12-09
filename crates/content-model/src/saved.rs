//! A saved layout: the app's localStorage value, and the `layout.json` of a
//! layout download, which `cg apply-layout` reads
//! (docs/data-map.md#saved-layout-localstorage).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::graph::Position;

pub const SAVED_LAYOUT_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedLayout {
    pub version: u32,
    /// Node id → where it was put.
    pub anchors: BTreeMap<String, SavedPosition>,
}

/// A [`Position`] as written here: `x` is left out rather than `null`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedPosition {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i64>,
    pub y: i64,
}

impl From<Position> for SavedPosition {
    fn from(p: Position) -> Self {
        SavedPosition { x: p.x, y: p.y }
    }
}

impl From<SavedPosition> for Position {
    fn from(p: SavedPosition) -> Self {
        Position { x: p.x, y: p.y }
    }
}

impl SavedLayout {
    pub fn new(anchors: impl IntoIterator<Item = (String, Position)>) -> Self {
        SavedLayout {
            version: SAVED_LAYOUT_VERSION,
            anchors: anchors.into_iter().map(|(id, p)| (id, p.into())).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_shape() {
        let layout = SavedLayout::new([
            ("b".to_string(), Position { x: Some(12), y: 3 }),
            ("a".to_string(), Position { x: None, y: 6 }),
        ]);
        let json = serde_json::to_string(&layout).unwrap();
        assert_eq!(json, r#"{"version":1,"anchors":{"a":{"y":6},"b":{"x":12,"y":3}}}"#);
        assert_eq!(serde_json::from_str::<SavedLayout>(&json).unwrap(), layout);
    }
}
