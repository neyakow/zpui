//! Event submission and three-phase dispatch.

use zpui_core::id::ElementId;
use zpui_input::{Dispatch, Event, EventContext, Phase};

use crate::frame::{FrameContext, FrameEventHandler};
use crate::{Result, Ui};

/// Callback installed by applications to observe dispatched events.
pub(crate) type EventHandler = dyn for<'a> FnMut(Dispatch<'a>, &mut EventContext);

#[allow(clippy::too_many_arguments)]
fn call_handler(
    handler: Option<&mut EventHandler>,
    context: &mut EventContext,
    event: &Event,
    phase: Phase,
    target: ElementId,
    current: ElementId,
    frame_handler: Option<&mut FrameEventHandler>,
    frame_context: Option<&mut FrameContext<'_>>,
) {
    let dispatch = Dispatch {
        event,
        phase,
        target,
        current,
    };
    if let Some(handler) = handler {
        handler(dispatch, context);
    }
    if let (Some(observer), Some(frame_context)) = (frame_handler, frame_context) {
        observer(dispatch, context, frame_context);
    }
}

fn reborrow_context<'a, 'c>(
    context: &'a mut Option<&mut FrameContext<'c>>,
) -> Option<&'a mut FrameContext<'c>> {
    context.as_mut().map(|context| &mut **context)
}

fn reborrow_handler<'a>(
    handler: &'a mut Option<&mut FrameEventHandler>,
) -> Option<&'a mut FrameEventHandler> {
    handler.as_mut().map(|handler| &mut **handler)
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
        self.dispatch_to_inner(event, target, None, None)
    }

    fn dispatch_to_inner(
        &mut self,
        event: &Event,
        target: ElementId,
        mut frame_context: Option<&mut FrameContext<'_>>,
        mut frame_handler: Option<&mut FrameEventHandler>,
    ) -> bool {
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

        for &current in path_buf.iter().take(len - 1) {
            call_handler(
                event_handler.as_deref_mut(),
                context,
                event,
                Phase::Capture,
                target,
                current,
                reborrow_handler(&mut frame_handler),
                reborrow_context(&mut frame_context),
            );
            if context.is_stopped() {
                return true;
            }
        }
        call_handler(
            event_handler.as_deref_mut(),
            context,
            event,
            Phase::Target,
            target,
            target,
            reborrow_handler(&mut frame_handler),
            reborrow_context(&mut frame_context),
        );
        if context.is_stopped() {
            return true;
        }
        for &current in path_buf[..len - 1].iter().rev() {
            call_handler(
                event_handler.as_deref_mut(),
                context,
                event,
                Phase::Bubble,
                target,
                current,
                reborrow_handler(&mut frame_handler),
                reborrow_context(&mut frame_context),
            );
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
        self.submit_event_inner(event, None, None)
    }

    /// Scheduler entry point: submits one queued event with frame context.
    pub(crate) fn submit_event_with_frame(
        &mut self,
        event: Event,
        context: &mut FrameContext<'_>,
        frame_handler: Option<&mut FrameEventHandler>,
    ) -> Result<bool> {
        self.submit_event_inner(event, Some(context), frame_handler)
    }

    fn submit_event_inner(
        &mut self,
        event: Event,
        mut frame_context: Option<&mut FrameContext<'_>>,
        mut frame_handler: Option<&mut FrameEventHandler>,
    ) -> Result<bool> {
        let meta = *event.meta();
        match event {
            Event::PointerMoved { point, .. } => {
                let target = self.hit_test(point);
                if target != self.hover {
                    if let Some(previous) = self.hover.take() {
                        let leave = Event::pointer_leave(point).with_meta(meta);
                        self.dispatch_to_inner(
                            &leave,
                            previous,
                            reborrow_context(&mut frame_context),
                            reborrow_handler(&mut frame_handler),
                        );
                    }
                    if let Some(id) = target {
                        let enter = Event::pointer_enter(point).with_meta(meta);
                        self.dispatch_to_inner(
                            &enter,
                            id,
                            reborrow_context(&mut frame_context),
                            reborrow_handler(&mut frame_handler),
                        );
                    }
                    self.hover = target;
                }
                Ok(target.is_some_and(|id| {
                    self.dispatch_to_inner(
                        &event,
                        id,
                        reborrow_context(&mut frame_context),
                        reborrow_handler(&mut frame_handler),
                    )
                }))
            }
            Event::PointerDown { point, .. } => {
                let Some(target) = self.hit_test(point) else {
                    return Ok(false);
                };
                if self.tree.get(target).is_some_and(|node| node.focusable) {
                    self.request_focus(target)?;
                }
                Ok(self.dispatch_to_inner(
                    &event,
                    target,
                    reborrow_context(&mut frame_context),
                    reborrow_handler(&mut frame_handler),
                ))
            }
            Event::PointerEnter { point, .. } | Event::PointerLeave { point, .. } => {
                Ok(self.hit_test(point).is_some_and(|target| {
                    self.dispatch_to_inner(
                        &event,
                        target,
                        reborrow_context(&mut frame_context),
                        reborrow_handler(&mut frame_handler),
                    )
                }))
            }
            Event::PointerUp { point, .. } | Event::PointerCancel { point, .. } => {
                Ok(self.hit_test(point).is_some_and(|target| {
                    self.dispatch_to_inner(
                        &event,
                        target,
                        reborrow_context(&mut frame_context),
                        reborrow_handler(&mut frame_handler),
                    )
                }))
            }
            Event::KeyDown { .. } | Event::KeyUp { .. } | Event::TextInput { .. } => {
                let target = self.focus.map_or(ElementId::ROOT, |record| record.id);
                Ok(self.dispatch_to_inner(
                    &event,
                    target,
                    reborrow_context(&mut frame_context),
                    reborrow_handler(&mut frame_handler),
                ))
            }
            Event::FocusIn { id, .. } | Event::FocusOut { id, .. } => Ok(self.dispatch_to_inner(
                &event,
                id,
                reborrow_context(&mut frame_context),
                reborrow_handler(&mut frame_handler),
            )),
        }
    }
}
