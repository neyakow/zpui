//! Deterministic, GPU-independent hit testing.
//!
//! Hit testing consumes a scene snapshot rather than reading the live element
//! tree. The runtime rebuilds that snapshot from current layout on every
//! composition, so hit results cannot refer to detached elements.

use zpui_core::geometry::{Point, Rect};
use zpui_core::id::ElementId;

/// One hit-testable element in a scene snapshot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitNode {
    /// Element to return when this node is hit.
    pub id: ElementId,
    /// Computed bounds of the element.
    pub rect: Rect,
    /// Region inherited from ancestors that may clip this element.
    pub clip: Rect,
    /// Whether the element and its ancestors are visible.
    pub visible: bool,
    /// Whether pointer events may target this element.
    pub interactive: bool,
}

/// A snapshot of hit-testable elements in document order.
///
/// Document order is also stacking order: later siblings and their descendants
/// paint above earlier siblings. The runtime appends nodes in pre-order.
#[derive(Debug, Default, Clone)]
pub struct HitScene {
    nodes: Vec<HitNode>,
}

impl HitScene {
    /// Creates an empty scene.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty scene with room for `capacity` nodes.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            nodes: Vec::with_capacity(capacity),
        }
    }

    /// Appends a node in document order.
    pub fn push(&mut self, node: HitNode) {
        self.nodes.push(node);
    }

    /// Removes all nodes while retaining allocated capacity.
    pub fn clear(&mut self) {
        self.nodes.clear();
    }

    /// Returns the number of nodes.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Returns whether the scene has no nodes.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Borrows the nodes in document order.
    pub fn nodes(&self) -> &[HitNode] {
        &self.nodes
    }
}

/// Resolves the topmost interactive element under `point`.
///
/// Nodes are examined in reverse document order, which visits descendants
/// before ancestors and later siblings before earlier ones. A node is a
/// candidate only when it is visible, interactive, and the point lies inside
/// both its bounds and its inherited clip region.
pub fn hit_test(scene: &HitScene, point: Point) -> Option<ElementId> {
    scene.nodes.iter().rev().find_map(|node| {
        if node.visible
            && node.interactive
            && node.clip.contains(point)
            && node.rect.contains(point)
        {
            Some(node.id)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zpui_core::geometry::Size;
    use zpui_core::id::Key;

    fn node(key: u32, rect: Rect) -> HitNode {
        HitNode {
            id: ElementId::ROOT.child(&Key::from(key)),
            rect,
            clip: Rect::from_size(Size::new(100.0, 100.0)),
            visible: true,
            interactive: true,
        }
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect::new(Point::new(x, y), Size::new(width, height))
    }

    #[test]
    fn nested_child_wins_over_ancestor() {
        let mut scene = HitScene::new();
        let root = node(0, rect(0.0, 0.0, 100.0, 100.0));
        let child = node(1, rect(10.0, 10.0, 20.0, 20.0));
        scene.push(root);
        scene.push(child);
        assert_eq!(hit_test(&scene, Point::new(15.0, 15.0)), Some(child.id));
        assert_eq!(hit_test(&scene, Point::new(5.0, 5.0)), Some(root.id));
        assert_eq!(hit_test(&scene, Point::new(200.0, 200.0)), None);
    }

    #[test]
    fn later_sibling_wins_when_overlapping() {
        let mut scene = HitScene::new();
        let first = node(0, rect(0.0, 0.0, 50.0, 50.0));
        let second = node(1, rect(25.0, 25.0, 50.0, 50.0));
        scene.push(first);
        scene.push(second);
        assert_eq!(hit_test(&scene, Point::new(30.0, 30.0)), Some(second.id));
        assert_eq!(hit_test(&scene, Point::new(10.0, 10.0)), Some(first.id));
    }

    #[test]
    fn ancestor_clip_rejects_outside_points() {
        let mut scene = HitScene::new();
        let parent = node(0, rect(0.0, 0.0, 40.0, 40.0));
        scene.push(parent);
        let mut child = node(1, rect(10.0, 10.0, 30.0, 30.0));
        child.clip = rect(0.0, 0.0, 20.0, 20.0);
        scene.push(child);
        assert_eq!(hit_test(&scene, Point::new(15.0, 15.0)), Some(child.id));
        // Outside the inherited clip but inside both bounding boxes.
        assert_eq!(hit_test(&scene, Point::new(25.0, 25.0)), Some(parent.id));
    }

    #[test]
    fn invisible_and_non_interactive_nodes_are_skipped() {
        let mut scene = HitScene::new();
        let mut invisible = node(0, rect(0.0, 0.0, 50.0, 50.0));
        invisible.visible = false;
        let mut passive = node(1, rect(10.0, 10.0, 30.0, 30.0));
        passive.interactive = false;
        let active = node(2, rect(20.0, 20.0, 10.0, 10.0));
        scene.push(invisible);
        scene.push(passive);
        scene.push(active);
        assert_eq!(hit_test(&scene, Point::new(25.0, 25.0)), Some(active.id));
        assert_eq!(hit_test(&scene, Point::new(12.0, 12.0)), None);
    }

    #[test]
    fn scene_reuse_does_not_retain_stale_nodes() {
        let mut scene = HitScene::new();
        scene.push(node(0, rect(0.0, 0.0, 10.0, 10.0)));
        let stale = scene.nodes()[0].id;
        scene.clear();
        scene.push(node(1, rect(0.0, 0.0, 10.0, 10.0)));
        assert_ne!(scene.nodes()[0].id, stale);
        assert_eq!(
            hit_test(&scene, Point::new(5.0, 5.0)),
            Some(scene.nodes()[0].id)
        );
    }

    /// Deterministic pseudo-random property test: the result must always be a
    /// visible, interactive candidate, and no later node may outrank it.
    #[test]
    fn hit_result_is_always_topmost_candidate() {
        let mut seed = 0x1234_5678_9abc_def0_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let clip = rect(0.0, 0.0, 100.0, 100.0);
        for _ in 0..2000 {
            let mut scene = HitScene::with_capacity(8);
            for index in 0..8u32 {
                let mut candidate = node(
                    index,
                    rect(
                        (next() % 120) as f32 - 10.0,
                        (next() % 120) as f32 - 10.0,
                        (next() % 40) as f32,
                        (next() % 40) as f32,
                    ),
                );
                candidate.clip = clip;
                candidate.visible = next() % 4 != 0;
                candidate.interactive = next() % 5 != 0;
                scene.push(candidate);
            }
            let point = Point::new((next() % 120) as f32 - 10.0, (next() % 120) as f32 - 10.0);
            let is_candidate = |candidate: &HitNode| {
                candidate.visible
                    && candidate.interactive
                    && candidate.clip.contains(point)
                    && candidate.rect.contains(point)
            };
            match hit_test(&scene, point) {
                Some(id) => {
                    let index = scene.nodes().iter().position(|node| node.id == id).unwrap();
                    assert!(is_candidate(&scene.nodes()[index]));
                    assert!(!scene.nodes()[index + 1..].iter().any(is_candidate));
                }
                None => assert!(!scene.nodes().iter().any(is_candidate)),
            }
        }
    }
}
