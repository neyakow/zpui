# ADR-0015: Scheduler owns scheduling state; Ui owns UI state

- Status: Accepted
- Date: 2026-12-25

## Context

Putting queue, invalidation and callbacks inside `Ui` would create borrow
conflicts when callbacks need to raise invalidation or enqueue events, and
would blur the boundary between UI state and frame scheduling. A renderer or
window adapter also needs a stable attachment point that does not expose tree
internals.

## Decision

- `FrameScheduler` is a separate value owned by the application or window
  adapter. It owns the event queue, pending invalidation, pending spec/resize,
  event budget, frame counter and frame callbacks.
- `Ui` keeps ownership of the element tree, layout tree, focus, hover and
  direct event dispatch. The scheduler borrows `Ui` mutably only for the
  duration of `run_frame`.
- `Ui::compose`, `Ui::submit_event` and `Ui::set_available` remain immediate
  APIs for compatibility and tests. Scheduled equivalents route through the
  same internal phase helpers, so there is one implementation of each
  operation.
- A scheduler-aware event observer receives `Dispatch`, `EventContext` and a
  `FrameContext` that can invalidate or queue events. Animation, compose and
  paint callbacks share the same `FrameContext`; the paint callback is the
  future renderer attachment point.
- No windowing, timing or graphics dependency is introduced.

## Consequences

- Window adapters can hold `{ Ui, FrameScheduler }` and translate platform
  events into `queue_event` plus `run_frame` calls.
- Callbacks can request work without borrowing the whole UI.
- The immediate and scheduled paths must be kept behaviorally identical;
  integration tests cover both.
- Animation is a phase hook today; a dedicated animation subsystem can later
  own the callback and store its state on elements.
