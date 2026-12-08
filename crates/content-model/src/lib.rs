//! Reads a graph's Markdown files into a validated `Graph`.
//!
//! Empty until M1. See `docs/features/content-model.md`.

/// Whether a graph id names a test graph: folders whose names start with `_`
/// are hidden from the landing page unless `?debug` is set (docs/data-map.md).
pub fn is_test_graph(graph_id: &str) -> bool {
    graph_id.starts_with('_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn underscore_prefix_marks_test_graphs() {
        assert!(is_test_graph("_feature-test"));
        assert!(is_test_graph("_stress"));
        assert!(!is_test_graph("assignment"));
    }
}
