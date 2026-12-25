//! Deterministic, backend-independent frame scheduling.
//!
//! [`FrameScheduler`] owns the event queue, pending frame work and frame
//! callbacks. It drives a [`Ui`] through fixed phases but owns no window,
//! timer or GPU resource. See ADR-0013 through ADR-0015.

use std::collections::VecDeque;
use std::ops::{BitOr, BitOrAssign};

use zpui_core::geometry::Size;
use zpui_element::ElementSpec;
use zpui_input::{Dispatch, Event, EventContext};

use crate::{Result, Ui};

/// Typed work requested for a future frame.
///
/// Flags are bits so independent sources can invalidate without overwriting
/// each other. [`Self::normalized`] expands the dependency rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Invalidation(u8);

impl Invalidation {
    /// No pending work.
    pub const EMPTY: Self = Self(0);
    /// Queued input awaits delivery. Managed by the scheduler.
    pub const NEEDS_INPUT: Self = Self(1);
    /// The element description changed.
    pub const NEEDS_COMPOSE: Self = Self(2);
    /// Computed layout is stale.
    pub const NEEDS_LAYOUT: Self = Self(4);
    /// Visual output needs regeneration.
    pub const NEEDS_PAINT: Self = Self(8);
    /// Animation state needs advancing.
    pub const NEEDS_ANIMATION: Self = Self(16);

    /// Returns whether all bits of `other` are present.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Returns the union of two flag sets.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Adds flags to this set.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Removes flags from this set.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    /// Returns whether no work is pending.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Expands implied work: compose implies layout and paint, layout and
    /// animation imply paint. Input itself never implies visual work.
    pub fn normalized(self) -> Self {
        let mut result = self;
        if result.contains(Self::NEEDS_COMPOSE) {
            result.insert(Self::NEEDS_LAYOUT);
        }
        if result.contains(Self::NEEDS_LAYOUT) || result.contains(Self::NEEDS_ANIMATION) {
            result.insert(Self::NEEDS_PAINT);
        }
        result
    }
}

impl BitOr for Invalidation {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

impl BitOrAssign for Invalidation {
    fn bitor_assign(&mut self, rhs: Self) {
        self.insert(rhs);
    }
}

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
}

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
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dependency_rules_apply() {
        let compose = Invalidation::NEEDS_COMPOSE.normalized();
        assert!(compose.contains(Invalidation::NEEDS_LAYOUT));
        assert!(compose.contains(Invalidation::NEEDS_PAINT));
        assert_eq!(
            Invalidation::NEEDS_LAYOUT.normalized(),
            Invalidation::NEEDS_LAYOUT | Invalidation::NEEDS_PAINT
        );
        assert_eq!(
            Invalidation::NEEDS_ANIMATION.normalized(),
            Invalidation::NEEDS_ANIMATION | Invalidation::NEEDS_PAINT
        );
        assert_eq!(
            Invalidation::NEEDS_INPUT.normalized(),
            Invalidation::NEEDS_INPUT
        );
        assert_eq!(
            Invalidation::NEEDS_PAINT.normalized(),
            Invalidation::NEEDS_PAINT
        );
    }

    /// Normalization must be idempotent, additive and must never invent
    /// composition or input work from visual/animation flags.
    #[test]
    fn normalization_property() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        for _ in 0..512 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let raw = Invalidation((seed & 0x1f) as u8);
            let normalized = raw.normalized();
            assert!(normalized.contains(raw));
            assert_eq!(normalized, normalized.normalized());
            assert!(
                !normalized.contains(Invalidation::NEEDS_COMPOSE)
                    || raw.contains(Invalidation::NEEDS_COMPOSE)
            );
            assert!(
                !normalized.contains(Invalidation::NEEDS_INPUT)
                    || raw.contains(Invalidation::NEEDS_INPUT)
            );
            if normalized.contains(Invalidation::NEEDS_LAYOUT)
                || normalized.contains(Invalidation::NEEDS_ANIMATION)
                || normalized.contains(Invalidation::NEEDS_COMPOSE)
            {
                assert!(normalized.contains(Invalidation::NEEDS_PAINT));
            }
        }
    }

    #[test]
    fn budget_rejects_zero() {
        assert_eq!(FrameBudget::new(0), None);
        assert_eq!(
            FrameBudget::new(2).map(|budget| budget.max_events_per_frame),
            Some(2)
        );
    }
}
