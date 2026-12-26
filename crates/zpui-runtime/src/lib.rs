//! Headless UI runtime.
//!
//! [`Ui`] owns the retained element tree, its layout tree and a current hit
//! test snapshot, and drives the compose → reconcile → layout pipeline. Event
//! submission and focus management work without a window or GPU; platform
//! adapters translate native events into [`zpui_input::Event`] values and pass
//! them to [`Ui::submit_event`].
//!
//! Retained callers compose when their data changes. Immediate-mode callers
//! compose every frame. Both use [`Ui::compose`] and therefore share exactly
//! the same reconciliation and layout path (see ADR-0003).

mod dispatch;
mod focus;
mod frame;

use std::collections::HashMap;

use zpui_core::geometry::{Point, Rect, Size};
use zpui_core::id::ElementId;
use zpui_core::style::{LayoutStyle, clips_content, is_visible};
use zpui_element::{ElementNode, ElementSpec, ElementTree, ReconcileError, StateSlots};
use zpui_input::{EventContext, HitNode, HitScene};
use zpui_layout::{LayoutEngine, LayoutError, LayoutNode, MeasureRequest, Result as LayoutResult};

use dispatch::EventHandler;
use focus::FocusRecord;

pub use focus::FocusError;
pub use frame::{FrameBudget, FrameContext, FrameEventHandler, FrameResult, FrameScheduler};
pub use zpui_core::invalidation::Invalidation;

/// Errors produced by the headless runtime.
#[derive(Debug, thiserror::Error)]
pub enum UiError {
    /// The element tree rejected a description.
    #[error(transparent)]
    Reconcile(#[from] ReconcileError),
    /// The layout engine failed.
    #[error(transparent)]
    Layout(#[from] LayoutError),
    /// A focus request named an invalid or non-focusable element.
    #[error(transparent)]
    Focus(#[from] FocusError),
    /// The renderer or draw provider failed.
    #[error(transparent)]
    Render(#[from] zpui_renderer::RenderError),
}

/// Result type for runtime operations.
pub type Result<T> = core::result::Result<T, UiError>;

type MeasureHandler = dyn FnMut(MeasureRequest, ElementId) -> Size;

/// A headless UI instance.
///
/// One `Ui` corresponds to one logical window's content. It owns all element,
/// layout and interaction state; no global mutable state is involved.
pub struct Ui {
    tree: ElementTree,
    layout: LayoutEngine,
    layout_by_id: HashMap<ElementId, LayoutNode>,
    id_by_layout: HashMap<LayoutNode, ElementId>,
    root_layout: LayoutNode,
    available: Size,
    measure_handler: Option<Box<MeasureHandler>>,
    hit_scene: HitScene,
    event_handler: Option<Box<EventHandler>>,
    context: EventContext,
    path_buf: Vec<ElementId>,
    focus: Option<FocusRecord>,
    hover: Option<ElementId>,
    focus_buf: Vec<ElementId>,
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
            hit_scene: HitScene::new(),
            event_handler: None,
            context: EventContext::default(),
            path_buf: Vec::new(),
            focus: None,
            hover: None,
            focus_buf: Vec::new(),
        };
        runtime.sync_layout()?;
        runtime.compute_layout()?;
        runtime.build_hit_scene()?;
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

    /// Updates the available space and recomputes layout and hit testing.
    pub fn set_available(&mut self, available: Size) -> Result<()> {
        self.apply_available(available);
        self.rebuild_layout()
    }

    /// Applies a new description, then reconciles, lays out and refreshes input state.
    ///
    /// This is the immediate escape hatch. Applications using [`FrameScheduler`]
    /// should call [`FrameScheduler::schedule_compose`] instead so the compose
    /// and layout phases remain separate.
    pub fn compose(&mut self, spec: ElementSpec) -> Result<()> {
        self.apply_spec(spec)?;
        self.rebuild_layout()
    }

    /// Reconciles a description without touching layout.
    pub(crate) fn apply_spec(&mut self, spec: ElementSpec) -> Result<()> {
        self.tree.reconcile(spec)?;
        self.invalidate_focus();
        Ok(())
    }

    /// Replaces the available space without recomputing layout.
    pub(crate) fn apply_available(&mut self, available: Size) {
        self.available = available;
    }

    /// Recomputes layout and the hit-test snapshot from the current tree.
    pub(crate) fn rebuild_layout(&mut self) -> Result<()> {
        self.sync_layout()?;
        self.compute_layout()?;
        self.build_hit_scene()
    }

    /// Returns the available logical viewport size.
    pub fn available(&self) -> Size {
        self.available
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

    /// Resolves the topmost interactive element under a logical point.
    ///
    /// Results come from the snapshot rebuilt by the last `new`, `compose` or
    /// `set_available`, so they never name a detached element.
    pub fn hit_test(&self, point: Point) -> Option<ElementId> {
        zpui_input::hit_test(&self.hit_scene, point)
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
        node: &ElementNode,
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

    fn build_hit_scene(&mut self) -> Result<()> {
        let mut scene = HitScene::with_capacity(self.layout_by_id.len());
        let viewport = Rect::from_size(self.available);
        Self::append_hit_nodes(
            &self.tree.root,
            &self.layout,
            &self.layout_by_id,
            viewport,
            &mut scene,
        )?;
        self.hit_scene = scene;
        Ok(())
    }

    fn append_hit_nodes(
        node: &ElementNode,
        layout: &LayoutEngine,
        by_id: &HashMap<ElementId, LayoutNode>,
        inherited_clip: Rect,
        scene: &mut HitScene,
    ) -> Result<()> {
        if !is_visible(&node.style) {
            return Ok(());
        }
        let Some(&handle) = by_id.get(&node.id) else {
            return Ok(());
        };
        let rect = layout.rect(handle)?;
        let own_clip = inherited_clip
            .intersect(rect)
            .unwrap_or_else(|| Rect::from_size(Size::ZERO));
        scene.push(HitNode {
            id: node.id,
            rect,
            clip: inherited_clip,
            visible: true,
            interactive: node.interactive,
        });
        let child_clip = if clips_content(&node.style) {
            own_clip
        } else {
            inherited_clip
        };
        for child in &node.children {
            Self::append_hit_nodes(child, layout, by_id, child_clip, scene)?;
        }
        Ok(())
    }
}

/// Helpers for constructing specs and submitting events.
pub mod prelude {
    pub use crate::{FrameBudget, FrameResult, FrameScheduler, Invalidation};
    pub use zpui_core::geometry::{Point, Rect, Size};
    pub use zpui_core::id::Key;
    pub use zpui_core::style::{LayoutStyle, LayoutStyleExt};
    pub use zpui_element::{ElementSpec, Props};
    pub use zpui_input::{
        Dispatch, Event, EventContext, Key as KeyboardKey, Modifiers, NamedKey, Phase,
        PointerButton,
    };
    pub use zpui_renderer::{
        DrawCommand, DrawList, FrameInfo, PhysicalSize, RenderError, Renderer, TextureId, Viewport,
    };
}
