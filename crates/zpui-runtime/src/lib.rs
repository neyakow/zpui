//! Headless UI runtime.
//!
//! [`Ui`] owns the retained element tree and its layout tree, and drives the
//! compose → reconcile → layout pipeline. It deliberately knows nothing about
//! windows, events or GPU resources: those subsystems will attach to this core
//! in later stages.
//!
//! Retained callers compose when their data changes. Immediate-mode callers
//! compose every frame. Both use [`Ui::compose`] and therefore share exactly
//! the same reconciliation and layout path (see ADR-0003).

use std::collections::HashMap;

use zpui_core::geometry::{Rect, Size};
use zpui_core::id::ElementId;
use zpui_core::style::LayoutStyle;
use zpui_element::{ElementSpec, ElementTree, ReconcileError, StateSlots};
use zpui_layout::{LayoutEngine, LayoutError, LayoutNode, MeasureRequest, Result as LayoutResult};

/// Errors produced by the headless runtime.
#[derive(Debug, thiserror::Error)]
pub enum UiError {
    /// The element tree rejected a description.
    #[error(transparent)]
    Reconcile(#[from] ReconcileError),
    /// The layout engine failed.
    #[error(transparent)]
    Layout(#[from] LayoutError),
}

/// Result type for runtime operations.
pub type Result<T> = core::result::Result<T, UiError>;

type MeasureHandler = dyn FnMut(MeasureRequest, ElementId) -> Size;

/// A headless UI instance.
///
/// One `Ui` corresponds to one logical window's content. It owns all element
/// and layout state; no global mutable state is involved.
pub struct Ui {
    tree: ElementTree,
    layout: LayoutEngine,
    layout_by_id: HashMap<ElementId, LayoutNode>,
    id_by_layout: HashMap<LayoutNode, ElementId>,
    root_layout: LayoutNode,
    available: Size,
    measure_handler: Option<Box<MeasureHandler>>,
}

impl Ui {
    /// Creates a runtime from an initial element description and viewport size.
    pub fn new(spec: ElementSpec, available: Size) -> Result<Self> {
        let tree = ElementTree::new(spec)?;
        let mut layout = LayoutEngine::new();
        // A real temporary handle keeps the field initialized; `sync_layout`
        // clears the engine and replaces it with the tree's actual root.
        let root_layout = layout.create_leaf(LayoutStyle::default())?;
        let mut runtime = Self {
            tree,
            layout,
            layout_by_id: HashMap::new(),
            id_by_layout: HashMap::new(),
            root_layout,
            available,
            measure_handler: None,
        };
        runtime.sync_layout()?;
        runtime.compute_layout()?;
        Ok(runtime)
    }

    /// Installs a callback that supplies intrinsic sizes for measured leaves.
    ///
    /// The text subsystem will use this hook to measure shaped text. The
    /// callback receives the owning element's identity alongside Taffy's
    /// constraints.
    pub fn set_measure_handler<F>(&mut self, handler: F)
    where
        F: FnMut(MeasureRequest, ElementId) -> Size + 'static,
    {
        self.measure_handler = Some(Box::new(handler));
    }

    /// Updates the available space and recomputes layout.
    pub fn set_available(&mut self, available: Size) -> Result<()> {
        self.available = available;
        self.compute_layout()
    }

    /// Applies a new description, then reconciles and lays out the tree.
    pub fn compose(&mut self, spec: ElementSpec) -> Result<()> {
        self.tree.reconcile(spec)?;
        self.sync_layout()?;
        self.compute_layout()
    }

    /// Borrows the retained tree.
    pub fn tree(&self) -> &ElementTree {
        &self.tree
    }

    /// Borrows state for one element, if it exists.
    pub fn state_mut(&mut self, id: ElementId) -> Option<&mut StateSlots> {
        self.tree.get_mut(id).map(|node| &mut node.state)
    }

    /// Returns the computed rectangle of an element, if it participates in layout.
    pub fn rect(&self, id: ElementId) -> Option<Rect> {
        let node = *self.layout_by_id.get(&id)?;
        self.layout.rect(node).ok()
    }

    /// Returns the root element's rectangle.
    pub fn root_rect(&self) -> Rect {
        self.layout
            .rect(self.root_layout)
            .expect("root layout is computed by new/compose")
    }

    fn sync_layout(&mut self) -> LayoutResult<()> {
        // The first implementation rebuilds the layout tree wholesale. It is
        // correct and bounded by the element count; incremental syncing is a
        // later optimization that must preserve the same public behavior.
        self.layout.clear();
        self.layout_by_id.clear();
        self.id_by_layout.clear();
        self.root_layout = Self::sync_node(
            &mut self.layout,
            &self.tree.root,
            &mut self.layout_by_id,
            &mut self.id_by_layout,
        )?;
        Ok(())
    }

    fn sync_node(
        layout: &mut LayoutEngine,
        node: &zpui_element::ElementNode,
        by_id: &mut HashMap<ElementId, LayoutNode>,
        by_layout: &mut HashMap<LayoutNode, ElementId>,
    ) -> LayoutResult<LayoutNode> {
        let children = node
            .children
            .iter()
            .map(|child| Self::sync_node(layout, child, by_id, by_layout))
            .collect::<LayoutResult<Vec<_>>>()?;
        let handle = if children.is_empty() {
            layout.create_leaf(node.style.clone())?
        } else {
            layout.create_container(node.style.clone(), &children)?
        };
        by_id.insert(node.id, handle);
        by_layout.insert(handle, node.id);
        Ok(handle)
    }

    fn compute_layout(&mut self) -> Result<()> {
        let Ui {
            layout,
            id_by_layout,
            root_layout,
            available,
            measure_handler,
            ..
        } = self;
        layout
            .compute_with_measure(*root_layout, *available, |request| {
                let id = id_by_layout
                    .get(&request.node)
                    .copied()
                    .unwrap_or(ElementId::ROOT);
                match measure_handler.as_mut() {
                    Some(handler) => handler(request, id),
                    None => Size::ZERO,
                }
            })
            .map_err(UiError::from)
    }
}

/// Helpers for constructing specs in tests and examples.
pub mod prelude {
    pub use zpui_core::geometry::{Point, Rect, Size};
    pub use zpui_core::id::Key;
    pub use zpui_core::style::{LayoutStyle, LayoutStyleExt};
    pub use zpui_element::{ElementSpec, Props};
}
