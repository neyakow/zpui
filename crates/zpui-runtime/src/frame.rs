//! Deterministic, backend-independent frame scheduling.
//!
//! [`FrameScheduler`] owns the event queue, pending frame work and frame
//! callbacks. It drives a [`Ui`] through fixed phases but owns no window,
//! timer or GPU resource. See ADR-0013 through ADR-0015.

use std::collections::VecDeque;

use zpui_core::geometry::Size;
use zpui_core::id::ElementId;
use zpui_core::invalidation::Invalidation;
use zpui_element::{ElementNode, ElementSpec};
use zpui_input::{Dispatch, Event, EventContext};
use zpui_renderer::{DrawList, FrameInfo, PhysicalSize, RenderError, Renderer, Viewport};
use zpui_state::StateStore;

use crate::{Result, Ui};

/// Bounds on work performed by one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameBudget {
    /// Maximum number of queued events delivered in one frame.
    pub max_events_per_frame: usize,
}

impl FrameBudget {
    /// Creates a budget. Zero events per frame is not useful and is rejected.
    pub fn new(max_events_per_frame: usize) -> Option<Self> {
        (max_events_per_frame > 0).then_some(Self {
            max_events_per_frame,
        })
    }
}

impl Default for FrameBudget {
    fn default() -> Self {
        Self {
            max_events_per_frame: 64,
        }
    }
}

/// What one executed frame actually did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameResult {
    /// Monotonic frame number, starting at one.
    pub frame: u64,
    /// Number of queued events delivered in this frame.
    pub events_processed: usize,
    /// Whether composition ran.
    pub composed: bool,
    /// Whether layout and hit-scene rebuild ran.
    pub laid_out: bool,
    /// Whether the animation callback ran.
    pub animated: bool,
    /// Whether the paint callback ran.
    pub painted: bool,
    /// Work pending after this frame.
    pub pending: Invalidation,
    /// Events still queued after this frame.
    pub queued_events: usize,
    /// Whether a renderer submitted draw commands in this frame.
    pub rendered: bool,
}

/// Context passed to frame callbacks.
#[derive(Debug)]
pub struct FrameContext<'a> {
    /// Number of the frame being executed.
    pub frame: u64,
    invalidation: &'a mut Invalidation,
    queue: &'a mut VecDeque<Event>,
}

impl FrameContext<'_> {
    /// Queues an event for a later frame.
    pub fn queue_event(&mut self, event: Event) {
        self.queue.push_back(event);
    }

    /// Removes the next queued event for the input phase.
    pub(crate) fn pop_event(&mut self) -> Option<Event> {
        self.queue.pop_front()
    }

    /// Requests work for a later frame.
    ///
    /// Invalidation raised during a frame is never processed in that same
    /// frame; it is pending for the next one.
    pub fn invalidate(&mut self, flags: Invalidation) {
        self.invalidation.insert(flags);
    }

    /// Returns work already requested for later frames.
    pub fn pending(&self) -> Invalidation {
        *self.invalidation
    }
}

/// Scheduler-aware event observer, invoked for each delivered phase.
pub type FrameEventHandler =
    dyn for<'a, 'b> FnMut(Dispatch<'a>, &mut EventContext, &mut FrameContext<'b>);

type FrameCallback = dyn FnMut(&mut FrameContext);

fn collect_live_owners(node: &ElementNode, out: &mut Vec<(ElementId, u64)>) {
    out.push((node.id, node.instance));
    for child in &node.children {
        collect_live_owners(child, out);
    }
}

fn reborrow_event_handler<'a>(
    handler: &'a mut Option<&mut FrameEventHandler>,
) -> Option<&'a mut FrameEventHandler> {
    handler.as_mut().map(|handler| &mut **handler)
}

fn run_with_context(
    frame: u64,
    invalidation: &mut Invalidation,
    queue: &mut VecDeque<Event>,
    action: impl FnOnce(&mut FrameContext<'_>) -> Result<()>,
) -> Result<()> {
    let mut context = FrameContext {
        frame,
        invalidation,
        queue,
    };
    action(&mut context)
}

/// A backend-independent frame scheduler.
///
/// The scheduler is owned by an application or window adapter; it borrows a
/// [`Ui`] mutably only while executing a frame. Frames are demand-driven:
/// without pending invalidation or queued events, no phase runs.
pub struct FrameScheduler {
    invalidation: Invalidation,
    queue: VecDeque<Event>,
    budget: FrameBudget,
    frame: u64,
    pending_spec: Option<ElementSpec>,
    pending_available: Option<Size>,
    event_handler: Option<Box<FrameEventHandler>>,
    animation_handler: Option<Box<FrameCallback>>,
    compose_handler: Option<Box<FrameCallback>>,
    paint_handler: Option<Box<FrameCallback>>,
    renderer: Option<Box<dyn Renderer>>,
    draw_provider: Option<Box<DrawProvider>>,
    scale_factor: f32,
    last_physical: Option<PhysicalSize>,
}

type DrawProvider = dyn FnMut(&Ui, &Viewport) -> core::result::Result<DrawList, RenderError>;

impl Default for FrameScheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameScheduler {
    /// Creates an idle scheduler with the default event budget.
    pub fn new() -> Self {
        Self {
            invalidation: Invalidation::EMPTY,
            queue: VecDeque::new(),
            budget: FrameBudget::default(),
            frame: 0,
            pending_spec: None,
            pending_available: None,
            event_handler: None,
            animation_handler: None,
            compose_handler: None,
            paint_handler: None,
            renderer: None,
            draw_provider: None,
            scale_factor: 1.0,
            last_physical: None,
        }
    }

    /// Requests typed work for a future frame.
    pub fn invalidate(&mut self, flags: Invalidation) {
        self.invalidation.insert(flags);
    }

    /// Returns the normalized work that would run in the next frame.
    pub fn pending_invalidation(&self) -> Invalidation {
        let mut pending = self.invalidation.normalized();
        if !self.queue.is_empty() {
            pending.insert(Invalidation::NEEDS_INPUT);
        }
        pending
    }

    /// Queues an event for a future frame.
    ///
    /// Events submitted during a frame are processed by the next frame, never
    /// by the frame whose callbacks produced them.
    pub fn queue_event(&mut self, event: Event) {
        self.queue.push_back(event);
    }

    /// Returns the number of events waiting for delivery.
    pub fn queued_events(&self) -> usize {
        self.queue.len()
    }

    /// Schedules an element description for the compose phase.
    /// A replacement spec supersedes any earlier pending spec.
    pub fn schedule_compose(&mut self, spec: ElementSpec) {
        self.pending_spec = Some(spec);
        self.invalidate(Invalidation::NEEDS_COMPOSE);
    }

    /// Schedules a viewport resize for the layout phase.
    pub fn schedule_available(&mut self, available: Size) {
        self.pending_available = Some(available);
        self.invalidate(Invalidation::NEEDS_LAYOUT);
    }

    /// Replaces the per-frame event budget.
    pub fn set_event_budget(&mut self, budget: FrameBudget) {
        self.budget = budget;
    }

    /// Returns the current event budget.
    pub fn event_budget(&self) -> FrameBudget {
        self.budget
    }

    /// Installs an observer called for each dispatched phase during frames.
    pub fn set_frame_event_handler<F>(&mut self, handler: F)
    where
        F: for<'a, 'b> FnMut(Dispatch<'a>, &mut EventContext, &mut FrameContext<'b>) + 'static,
    {
        self.event_handler = Some(Box::new(handler));
    }

    /// Installs the animation-phase callback.
    pub fn set_animation_handler<F>(&mut self, handler: F)
    where
        F: FnMut(&mut FrameContext) + 'static,
    {
        self.animation_handler = Some(Box::new(handler));
    }

    /// Installs the compose-phase callback, invoked after any scheduled spec
    /// has been reconciled.
    pub fn set_compose_handler<F>(&mut self, handler: F)
    where
        F: FnMut(&mut FrameContext) + 'static,
    {
        self.compose_handler = Some(Box::new(handler));
    }

    /// Installs the paint-phase callback.
    ///
    /// This is the attachment point for a future renderer; no rendering is
    /// performed by the scheduler itself.
    pub fn set_paint_handler<F>(&mut self, handler: F)
    where
        F: FnMut(&mut FrameContext) + 'static,
    {
        self.paint_handler = Some(Box::new(handler));
    }

    /// Installs a backend-neutral renderer.
    ///
    /// The renderer is owned by the scheduler, not by [`Ui`], and is used only
    /// by the paint phase when `NEEDS_PAINT` is set.
    pub fn set_renderer<R: Renderer + 'static>(&mut self, renderer: R) {
        self.renderer = Some(Box::new(renderer));
    }

    /// Installs the draw-list provider called during the paint phase.
    ///
    /// The provider receives the current UI state and viewport and returns
    /// validated draw commands. It is called only when rendering actually
    /// happens.
    pub fn set_draw_provider<F>(&mut self, provider: F)
    where
        F: FnMut(&Ui, &Viewport) -> core::result::Result<DrawList, RenderError> + 'static,
    {
        self.draw_provider = Some(Box::new(provider));
    }

    /// Sets the device scale factor for viewport conversion.
    pub fn set_scale_factor(&mut self, scale_factor: f32) -> core::result::Result<(), RenderError> {
        if !scale_factor.is_finite() || scale_factor <= 0.0 {
            return Err(RenderError::InvalidViewport("invalid scale factor"));
        }
        self.scale_factor = scale_factor;
        Ok(())
    }

    /// Executes one deterministic frame against `ui`.
    ///
    /// Phase order is input → animation → compose → layout → paint. Only
    /// requested phases run. Errors abort the remaining phases; pending work
    /// is retained so a later frame can recover.
    pub fn run_frame(&mut self, ui: &mut Ui) -> Result<FrameResult> {
        self.frame += 1;
        let mut work = core::mem::replace(&mut self.invalidation, Invalidation::EMPTY).normalized();
        if !self.queue.is_empty() {
            work.insert(Invalidation::NEEDS_INPUT);
        }
        let mut remaining = work;
        let mut result = FrameResult {
            frame: self.frame,
            events_processed: 0,
            composed: false,
            laid_out: false,
            animated: false,
            painted: false,
            pending: Invalidation::EMPTY,
            queued_events: 0,
            rendered: false,
        };
        if let Err(error) = self.execute_phases(ui, work, &mut remaining, &mut result) {
            remaining.remove(Invalidation::NEEDS_INPUT);
            self.invalidation.insert(remaining);
            return Err(error);
        }
        if !remaining.is_empty() {
            self.invalidation.insert(remaining);
        }
        result.pending = self.pending_invalidation();
        result.queued_events = self.queue.len();
        Ok(result)
    }

    /// Drains state notifications, applies their invalidation, prunes
    /// subscriptions whose element instances no longer exist, then runs a
    /// frame. This is the bridge between application state and scheduling;
    /// it does not require the state crate to know about the runtime.
    pub fn run_frame_with_state(
        &mut self,
        ui: &mut Ui,
        store: &mut StateStore,
    ) -> Result<FrameResult> {
        let mut live = Vec::new();
        collect_live_owners(&ui.tree().root, &mut live);
        store.retain_element_owners(&live);
        store.flush();
        self.invalidation.insert(store.take_pending_invalidation());
        self.run_frame(ui)
    }

    fn execute_phases(
        &mut self,
        ui: &mut Ui,
        work: Invalidation,
        remaining: &mut Invalidation,
        result: &mut FrameResult,
    ) -> Result<()> {
        let frame = result.frame;

        if work.contains(Invalidation::NEEDS_INPUT) {
            remaining.remove(Invalidation::NEEDS_INPUT);
            let count = self.budget.max_events_per_frame.min(self.queue.len());
            let mut raised = Invalidation::EMPTY;
            let mut event_handler = self.event_handler.as_deref_mut();
            let outcome = run_with_context(frame, &mut raised, &mut self.queue, |context| {
                for _ in 0..count {
                    let Some(event) = context.pop_event() else {
                        break;
                    };
                    ui.submit_event_with_frame(
                        event,
                        context,
                        reborrow_event_handler(&mut event_handler),
                    )?;
                    result.events_processed += 1;
                }
                Ok(())
            });
            self.invalidation.insert(raised);
            outcome?;
        }

        if work.contains(Invalidation::NEEDS_ANIMATION) {
            remaining.remove(Invalidation::NEEDS_ANIMATION);
            if let Some(mut handler) = self.animation_handler.take() {
                let mut raised = Invalidation::EMPTY;
                let outcome = run_with_context(frame, &mut raised, &mut self.queue, |context| {
                    handler(context);
                    Ok(())
                });
                self.animation_handler = Some(handler);
                self.invalidation.insert(raised);
                outcome?;
            }
            result.animated = true;
        }

        if work.contains(Invalidation::NEEDS_COMPOSE) {
            remaining.remove(Invalidation::NEEDS_COMPOSE);
            if let Some(spec) = self.pending_spec.take() {
                ui.apply_spec(spec)?;
            }
            if let Some(mut handler) = self.compose_handler.take() {
                let mut raised = Invalidation::EMPTY;
                let outcome = run_with_context(frame, &mut raised, &mut self.queue, |context| {
                    handler(context);
                    Ok(())
                });
                self.compose_handler = Some(handler);
                self.invalidation.insert(raised);
                outcome?;
            }
            result.composed = true;
        }

        if work.contains(Invalidation::NEEDS_LAYOUT) {
            remaining.remove(Invalidation::NEEDS_LAYOUT);
            if let Some(available) = self.pending_available.take() {
                ui.apply_available(available);
            }
            ui.rebuild_layout()?;
            result.laid_out = true;
        }

        if work.contains(Invalidation::NEEDS_PAINT) {
            remaining.remove(Invalidation::NEEDS_PAINT);
            if let Some(mut handler) = self.paint_handler.take() {
                let mut raised = Invalidation::EMPTY;
                let outcome = run_with_context(frame, &mut raised, &mut self.queue, |context| {
                    handler(context);
                    Ok(())
                });
                self.paint_handler = Some(handler);
                self.invalidation.insert(raised);
                outcome?;
            }
            result.painted = true;
        }

        if work.contains(Invalidation::NEEDS_PAINT) {
            let viewport = Viewport::new(ui.available(), self.scale_factor)
                .ok_or(RenderError::InvalidViewport("invalid UI viewport"))?;
            let physical = viewport.physical_size();
            if let (Some(provider), Some(renderer)) = (&mut self.draw_provider, &mut self.renderer)
            {
                let list = provider(ui, &viewport)?;
                if self.last_physical != Some(physical) {
                    renderer.resize(physical)?;
                    self.last_physical = Some(physical);
                }
                renderer.begin_frame(FrameInfo { frame, viewport })?;
                renderer.submit(&list)?;
                renderer.end_frame()?;
                result.rendered = true;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_rejects_zero() {
        assert_eq!(FrameBudget::new(0), None);
        assert_eq!(
            FrameBudget::new(2).map(|budget| budget.max_events_per_frame),
            Some(2)
        );
    }
}
