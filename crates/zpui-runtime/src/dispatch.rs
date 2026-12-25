//! Event submission and three-phase dispatch.

use zpui_core::id::ElementId;
use zpui_input::{Dispatch, Event, EventContext, Phase};

use crate::{Result, Ui};

/// Callback installed by applications to observe dispatched events.
pub(crate) type EventHandler = dyn for<'a> FnMut(Dispatch<'a>, &mut EventContext);

fn call_handler(
    handler: &mut EventHandler,
    context: &mut EventContext,
    event: &Event,
    phase: Phase,
    target: ElementId,
    current: ElementId,
) {
    handler(
        Dispatch {
            event,
            phase,
            target,
            current,
        },
        context,
    );
}

impl Ui {
    /// Installs the callback that receives every dispatched event.
    ///
    /// The handler is invoked once per phase per element in the target's path:
    /// capture (root → parent), target, then bubble (parent → root). Call
    /// [`EventContext::stop_propagation`] to stop after the current invocation.
    pub fn set_event_handler<F>(&mut self, handler: F)
    where
        F: for<'a> FnMut(Dispatch<'a>, &mut EventContext) + 'static,
    {
        self.event_handler = Some(Box::new(handler));
    }

    /// Delivers one event to `target` through capture, target and bubble phases.
    ///
    /// Returns `false` when the target is not in the current tree. Each event
    /// gets a fresh propagation context; stopping one event does not affect
    /// later events.
    pub(crate) fn dispatch_to(&mut self, event: &Event, target: ElementId) -> bool {
        if self.tree.get(target).is_none() {
            return false;
        }
        self.path_buf.clear();
        if !self.tree.path_to_into(target, &mut self.path_buf) {
            return false;
        }
        self.context = EventContext::default();
        let len = self.path_buf.len();

        let Ui {
            event_handler,
            context,
            path_buf,
            ..
        } = self;
        let Some(handler) = event_handler.as_mut() else {
            return true;
        };

        for &current in path_buf.iter().take(len - 1) {
            call_handler(handler, context, event, Phase::Capture, target, current);
            if context.is_stopped() {
                return true;
            }
        }
        call_handler(handler, context, event, Phase::Target, target, target);
        if context.is_stopped() {
            return true;
        }
        for &current in path_buf[..len - 1].iter().rev() {
            call_handler(handler, context, event, Phase::Bubble, target, current);
            if context.is_stopped() {
                return true;
            }
        }
        true
    }

    /// Submits a synthetic input event. No window or platform backend required.
    ///
    /// Pointer events are hit-tested against the current layout snapshot.
    /// `PointerMoved` also synthesizes `PointerLeave`/`PointerEnter` when the
    /// hovered element changes. Keyboard and text events target the focused
    /// element, or the root when nothing is focused. Explicit focus events are
    /// notifications only; use [`Ui::request_focus`] to change ownership.
    ///
    /// Returns `true` when a live target received the event.
    pub fn submit_event(&mut self, event: Event) -> Result<bool> {
        let meta = *event.meta();
        match event {
            Event::PointerMoved { point, .. } => {
                let target = self.hit_test(point);
                if target != self.hover {
                    if let Some(previous) = self.hover.take() {
                        let leave = Event::pointer_leave(point).with_meta(meta);
                        self.dispatch_to(&leave, previous);
                    }
                    if let Some(id) = target {
                        let enter = Event::pointer_enter(point).with_meta(meta);
                        self.dispatch_to(&enter, id);
                    }
                    self.hover = target;
                }
                Ok(target.is_some_and(|id| self.dispatch_to(&event, id)))
            }
            Event::PointerDown { point, .. } => {
                let Some(target) = self.hit_test(point) else {
                    return Ok(false);
                };
                if self.tree.get(target).is_some_and(|node| node.focusable) {
                    self.request_focus(target)?;
                }
                Ok(self.dispatch_to(&event, target))
            }
            Event::PointerEnter { point, .. } | Event::PointerLeave { point, .. } => Ok(self
                .hit_test(point)
                .is_some_and(|target| self.dispatch_to(&event, target))),
            Event::PointerUp { point, .. } | Event::PointerCancel { point, .. } => Ok(self
                .hit_test(point)
                .is_some_and(|target| self.dispatch_to(&event, target))),
            Event::KeyDown { .. } | Event::KeyUp { .. } | Event::TextInput { .. } => {
                let target = self.focus.map_or(ElementId::ROOT, |record| record.id);
                Ok(self.dispatch_to(&event, target))
            }
            Event::FocusIn { id, .. } | Event::FocusOut { id, .. } => {
                Ok(self.dispatch_to(&event, id))
            }
        }
    }
}
