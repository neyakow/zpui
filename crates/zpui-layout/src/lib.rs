//! GPU-independent layout engine.
//!
//! This crate owns a Taffy tree and translates between ZPUI's vocabulary and
//! Taffy's layout algorithms. It never touches a window, a renderer, or the
//! element tree, which makes the whole subsystem deterministic and testable in
//! isolation (see ADR-0002).

use taffy::prelude::TaffyMaxContent;
use taffy::{AvailableSpace, compute_leaf_layout};
use zpui_core::geometry::{Point, Rect, Size};
use zpui_core::style::LayoutStyle;

/// Errors produced by the layout subsystem.
#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    /// The layout backend rejected an operation.
    #[error("layout backend error: {0}")]
    Backend(String),
}

/// Result type for layout operations.
pub type Result<T> = core::result::Result<T, LayoutError>;

/// Handle to a node in a [`LayoutEngine`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayoutNode(taffy::NodeId);

/// Inputs supplied to a custom intrinsic-size measure callback.
#[derive(Debug, Clone, Copy)]
pub struct MeasureRequest {
    /// Node being measured.
    pub node: LayoutNode,
    /// Dimensions already decided by the parent; zero when unknown.
    pub known_size: Size,
    /// Soft constraint from the parent; infinite when unconstrained.
    pub available: Size,
    /// Size of the parent, used to resolve percentages.
    pub parent_size: Size,
}

/// A layout tree with explicit node lifecycle.
///
/// Nodes are owned by the engine. Dropping the engine drops all layout state.
#[derive(Debug)]
pub struct LayoutEngine {
    tree: taffy::TaffyTree<()>,
}

impl Default for LayoutEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutEngine {
    /// Creates an empty layout engine.
    pub fn new() -> Self {
        Self {
            tree: taffy::TaffyTree::new(),
        }
    }

    /// Discards all nodes and cached layout.
    ///
    /// Rebuilding the whole tree is correct but coarse. Incremental syncing
    /// belongs to a later stage, once the runtime owns a stable node map.
    pub fn clear(&mut self) {
        self.tree = taffy::TaffyTree::new();
    }

    /// Creates a leaf node with the given style.
    pub fn create_leaf(&mut self, style: LayoutStyle) -> Result<LayoutNode> {
        self.tree
            .new_leaf(style)
            .map(LayoutNode)
            .map_err(backend_error)
    }

    /// Creates a container node with the given style and children.
    pub fn create_container(
        &mut self,
        style: LayoutStyle,
        children: &[LayoutNode],
    ) -> Result<LayoutNode> {
        let ids: Vec<taffy::NodeId> = children.iter().map(|child| child.0).collect();
        self.tree
            .new_with_children(style, &ids)
            .map(LayoutNode)
            .map_err(backend_error)
    }

    /// Replaces the style of a node and invalidates cached layout.
    pub fn set_style(&mut self, node: LayoutNode, style: LayoutStyle) -> Result<()> {
        self.tree.set_style(node.0, style).map_err(backend_error)
    }

    /// Replaces the children of a node and invalidates cached layout.
    pub fn set_children(&mut self, node: LayoutNode, children: &[LayoutNode]) -> Result<()> {
        let ids: Vec<taffy::NodeId> = children.iter().map(|child| child.0).collect();
        self.tree.set_children(node.0, &ids).map_err(backend_error)
    }

    /// Marks a node dirty so the next computation revisits its subtree.
    pub fn mark_dirty(&mut self, node: LayoutNode) -> Result<()> {
        self.tree.mark_dirty(node.0).map_err(backend_error)
    }

    /// Returns whether a node needs recomputation.
    pub fn is_dirty(&self, node: LayoutNode) -> Result<bool> {
        self.tree.dirty(node.0).map_err(backend_error)
    }

    /// Removes a node and all of its descendants from the engine.
    pub fn remove_node(&mut self, node: LayoutNode) -> Result<()> {
        self.tree.remove(node.0).map(|_| ()).map_err(backend_error)
    }

    /// Computes layout for the subtree, with no custom content measurement.
    ///
    /// Intrinsic content size is zero unless a fixed size is present in the
    /// style. Use [`Self::compute_with_measure`] for text and other content.
    pub fn compute(&mut self, root: LayoutNode, available: Size) -> Result<()> {
        self.compute_with_measure(root, available, |_| Size::ZERO)
    }

    /// Computes layout using a callback that measures leaf content.
    ///
    /// Taffy calls the callback for leaves whose size is not fully specified.
    /// The callback returns the content's intrinsic size; padding, borders,
    /// constraints and positioning are still handled by the layout engine.
    pub fn compute_with_measure(
        &mut self,
        root: LayoutNode,
        available: Size,
        mut measure: impl FnMut(MeasureRequest) -> Size,
    ) -> Result<()> {
        self.tree
            .compute_layout_with_measure(
                root.0,
                to_available_space(available),
                |inputs, node_id, _, style| {
                    let request = MeasureRequest {
                        node: LayoutNode(node_id),
                        known_size: Size::new(
                            inputs.known_dimensions.width.unwrap_or(0.0),
                            inputs.known_dimensions.height.unwrap_or(0.0),
                        ),
                        available: Size::new(
                            definite_or_infinite(inputs.available_space.width),
                            definite_or_infinite(inputs.available_space.height),
                        ),
                        parent_size: Size::new(
                            inputs.parent_size.width.unwrap_or(0.0),
                            inputs.parent_size.height.unwrap_or(0.0),
                        ),
                    };
                    let measured = measure(request);
                    compute_leaf_layout(
                        inputs,
                        style,
                        |_, _| 0.0,
                        |_, _| taffy::Size {
                            width: measured.width,
                            height: measured.height,
                        },
                    )
                },
            )
            .map_err(backend_error)
    }

    /// Returns the computed rectangle of a node.
    pub fn rect(&self, node: LayoutNode) -> Result<Rect> {
        let layout = self.tree.layout(node.0).map_err(backend_error)?;
        Ok(Rect::new(
            Point::new(layout.location.x, layout.location.y),
            Size::new(layout.size.width, layout.size.height),
        ))
    }
}

fn backend_error(error: taffy::TaffyError) -> LayoutError {
    LayoutError::Backend(error.to_string())
}

fn to_available_space(size: Size) -> taffy::Size<AvailableSpace> {
    fn axis(value: f32) -> AvailableSpace {
        if value.is_finite() && value >= 0.0 {
            AvailableSpace::Definite(value)
        } else {
            AvailableSpace::MAX_CONTENT
        }
    }
    taffy::Size {
        width: axis(size.width),
        height: axis(size.height),
    }
}

fn definite_or_infinite(space: AvailableSpace) -> f32 {
    match space {
        AvailableSpace::Definite(value) => value,
        AvailableSpace::MaxContent | AvailableSpace::MinContent => f32::INFINITY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zpui_core::style::LayoutStyleExt;

    fn approx(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.001,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn fixed_siblings_in_row() {
        let mut engine = LayoutEngine::new();
        let a = engine.create_leaf(LayoutStyle::fixed(10.0, 20.0)).unwrap();
        let b = engine.create_leaf(LayoutStyle::fixed(30.0, 40.0)).unwrap();
        let root = engine
            .create_container(LayoutStyle::flex_row(), &[a, b])
            .unwrap();
        engine.compute(root, Size::new(100.0, 100.0)).unwrap();

        let a_rect = engine.rect(a).unwrap();
        let b_rect = engine.rect(b).unwrap();
        approx(a_rect.origin.x, 0.0);
        approx(a_rect.size.width, 10.0);
        approx(b_rect.origin.x, 10.0);
        approx(b_rect.size.height, 40.0);
    }

    #[test]
    fn flex_grow_consumes_free_space() {
        let mut engine = LayoutEngine::new();
        let fixed = engine.create_leaf(LayoutStyle::fixed(20.0, 50.0)).unwrap();
        let growing = engine
            .create_leaf(LayoutStyle::fixed(0.0, 50.0).with_grow(1.0))
            .unwrap();
        let root = engine
            .create_container(
                LayoutStyle::flex_row().with_size(
                    zpui_core::style::length(100.0),
                    zpui_core::style::length(50.0),
                ),
                &[fixed, growing],
            )
            .unwrap();
        engine.compute(root, Size::new(100.0, 50.0)).unwrap();

        approx(engine.rect(growing).unwrap().size.width, 80.0);
    }

    #[test]
    fn percentage_and_constraints() {
        let mut engine = LayoutEngine::new();
        let style = LayoutStyle::style().with_size(
            zpui_core::style::percent(50.0),
            zpui_core::style::length(10.0),
        );
        let child = engine.create_leaf(style.clone()).unwrap();
        let root = engine
            .create_container(
                LayoutStyle::flex_row().with_size(
                    zpui_core::style::length(200.0),
                    zpui_core::style::length(100.0),
                ),
                &[child],
            )
            .unwrap();
        engine.compute(root, Size::new(200.0, 100.0)).unwrap();
        approx(engine.rect(child).unwrap().size.width, 100.0);

        let mut constrained = style;
        constrained.max_size.width = taffy::LengthPercentageAuto::length(40.0);
        engine.set_style(child, constrained).unwrap();
        engine.compute(root, Size::new(200.0, 100.0)).unwrap();
        approx(engine.rect(child).unwrap().size.width, 40.0);
    }

    #[test]
    fn nested_layouts_are_deterministic() {
        let build = || {
            let mut engine = LayoutEngine::new();
            let a = engine.create_leaf(LayoutStyle::fixed(10.0, 10.0)).unwrap();
            let b = engine.create_leaf(LayoutStyle::fixed(10.0, 10.0)).unwrap();
            let column = engine
                .create_container(LayoutStyle::flex_column(), &[a, b])
                .unwrap();
            let c = engine.create_leaf(LayoutStyle::fixed(20.0, 20.0)).unwrap();
            let root = engine
                .create_container(LayoutStyle::flex_row(), &[column, c])
                .unwrap();
            engine.compute(root, Size::new(100.0, 100.0)).unwrap();
            (
                engine.rect(a).unwrap(),
                engine.rect(b).unwrap(),
                engine.rect(c).unwrap(),
            )
        };
        let first = build();
        let second = build();
        assert_eq!(first, second);
        approx(first.1.origin.y, 10.0);
        approx(first.2.origin.x, 10.0);
    }

    #[test]
    fn grid_tracks() {
        let mut engine = LayoutEngine::new();
        let a = engine
            .create_leaf(
                LayoutStyle::style()
                    .with_size(zpui_core::style::auto(), zpui_core::style::length(10.0)),
            )
            .unwrap();
        let b = engine
            .create_leaf(
                LayoutStyle::style()
                    .with_size(zpui_core::style::auto(), zpui_core::style::length(10.0)),
            )
            .unwrap();
        let style = LayoutStyle {
            display: taffy::Display::Grid,
            size: taffy::Size {
                width: zpui_core::style::length(100.0),
                height: zpui_core::style::length(100.0),
            },
            grid_template_columns: vec![
                taffy::GridTemplateComponent::Single(taffy::LengthPercentage::length(40.0).into()),
                taffy::GridTemplateComponent::Single(taffy::LengthPercentage::length(60.0).into()),
            ],
            ..LayoutStyle::default()
        };
        let root = engine.create_container(style, &[a, b]).unwrap();
        engine.compute(root, Size::new(100.0, 100.0)).unwrap();
        approx(engine.rect(a).unwrap().size.width, 40.0);
        approx(engine.rect(b).unwrap().origin.x, 40.0);
        approx(engine.rect(b).unwrap().size.width, 60.0);
    }

    #[test]
    fn custom_measure_controls_intrinsic_size() {
        let mut engine = LayoutEngine::new();
        let label = engine.create_leaf(LayoutStyle::style()).unwrap();
        let root = engine
            .create_container(LayoutStyle::flex_row(), &[label])
            .unwrap();
        engine
            .compute_with_measure(root, Size::new(200.0, 100.0), |request| {
                assert_eq!(request.node, label);
                Size::new(42.0, 9.0)
            })
            .unwrap();
        approx(engine.rect(label).unwrap().size.width, 42.0);
        approx(engine.rect(label).unwrap().size.height, 9.0);
    }

    #[test]
    fn style_changes_invalidate_layout() {
        let mut engine = LayoutEngine::new();
        let child = engine.create_leaf(LayoutStyle::fixed(10.0, 10.0)).unwrap();
        let root = engine
            .create_container(LayoutStyle::flex_row(), &[child])
            .unwrap();
        engine.compute(root, Size::new(100.0, 100.0)).unwrap();
        assert!(!engine.is_dirty(root).unwrap());
        engine
            .set_style(child, LayoutStyle::fixed(25.0, 10.0))
            .unwrap();
        assert!(engine.is_dirty(child).unwrap());
        engine.compute(root, Size::new(100.0, 100.0)).unwrap();
        approx(engine.rect(child).unwrap().size.width, 25.0);
    }
}
