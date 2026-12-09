//! `Scene`: everything the renderer draws, built by the app from the graph,
//! the layout and the reader's state. It carries no Markdown and no dates,
//! only shapes, colors, titles and styles.

/// Everything to draw. Colors are non-premultiplied sRGB, 0–1, as in CSS.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    /// Page background.
    pub background: [f32; 4],
    /// Drawn in order: a later node covers an earlier one, and wins picking.
    pub nodes: Vec<SceneNode>,
    /// Bars behind nodes whose date is a range.
    pub whiskers: Vec<SceneWhisker>,
    pub edges: Vec<SceneEdge>,
}

/// An arrow from one node (the cause) to another (the effect).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneEdge {
    /// Indices into `Scene::nodes`.
    pub source: usize,
    pub target: usize,
    pub strength: Strength,
    /// Greyed by a filter. An edge is also greyed when either end is.
    pub greyed: bool,
    pub emphasis: Emphasis,
}

/// Line style of an edge: weak is thin and dashed, strong is thick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Strength {
    Weak,
    #[default]
    Moderate,
    Strong,
}

/// The bar behind a ranged node, `|----[node]----|`, drawn at the node's
/// height in its color. It greys and dims with its node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneWhisker {
    /// Index into `Scene::nodes`.
    pub node: usize,
    /// World x of the range's start and end.
    pub x0: f32,
    pub x1: f32,
}

/// One node box. Its look comes from `kind`, `root`, `greyed` and `emphasis`
/// (docs/features/renderer.md, Nodes).
#[derive(Clone, Debug, PartialEq)]
pub struct SceneNode {
    /// Center of the box, in world units.
    pub center: [f32; 2],
    /// Width and height, in world units.
    pub size: [f32; 2],
    /// The category color (or the raw `color`).
    pub color: [f32; 4],
    pub title: String,
    pub kind: NodeKind,
    pub root: bool,
    /// Greyed out by a filter: faded, but still hoverable and clickable.
    pub greyed: bool,
    pub emphasis: Emphasis,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NodeKind {
    #[default]
    Major,
    Minor,
}

/// How hovering changes an item: the hovered node, the items lit around it,
/// or the dimmed rest. `Normal` when nothing is hovered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Emphasis {
    #[default]
    Normal,
    Hovered,
    Lit,
    Dimmed,
}

/// World-space rectangle: `min` is the top-left corner (y points down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl Rect {
    pub fn from_center(center: [f32; 2], size: [f32; 2]) -> Self {
        let h = [size[0] * 0.5, size[1] * 0.5];
        Rect { min: [center[0] - h[0], center[1] - h[1]], max: [center[0] + h[0], center[1] + h[1]] }
    }

    pub fn center(&self) -> [f32; 2] {
        [(self.min[0] + self.max[0]) * 0.5, (self.min[1] + self.max[1]) * 0.5]
    }

    pub fn size(&self) -> [f32; 2] {
        [self.max[0] - self.min[0], self.max[1] - self.min[1]]
    }

    pub fn contains(&self, p: [f32; 2]) -> bool {
        p[0] >= self.min[0] && p[0] <= self.max[0] && p[1] >= self.min[1] && p[1] <= self.max[1]
    }

    /// The smallest rectangle holding both.
    pub fn union(&self, other: &Rect) -> Rect {
        Rect {
            min: [self.min[0].min(other.min[0]), self.min[1].min(other.min[1])],
            max: [self.max[0].max(other.max[0]), self.max[1].max(other.max[1])],
        }
    }
}

impl SceneNode {
    pub fn rect(&self) -> Rect {
        Rect::from_center(self.center, self.size)
    }
}

impl Scene {
    /// The rectangle holding every node and whisker, or `None` for an empty scene.
    pub fn bounds(&self) -> Option<Rect> {
        let whiskers = self.whiskers.iter().filter_map(|w| {
            let y = self.nodes.get(w.node)?.center[1];
            Some(Rect { min: [w.x0, y], max: [w.x1, y] })
        });
        self.nodes.iter().map(SceneNode::rect).chain(whiskers).reduce(|a, b| a.union(&b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_basics() {
        let r = Rect::from_center([10.0, 20.0], [4.0, 2.0]);
        assert_eq!(r.min, [8.0, 19.0]);
        assert_eq!(r.size(), [4.0, 2.0]);
        assert_eq!(r.center(), [10.0, 20.0]);
        assert!(r.contains([12.0, 21.0]) && !r.contains([12.1, 21.0]));
        let u = r.union(&Rect::from_center([0.0, 0.0], [2.0, 2.0]));
        assert_eq!((u.min, u.max), ([-1.0, -1.0], [12.0, 21.0]));
    }
}
