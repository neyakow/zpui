# ADR-0014: Deterministic, bounded frame lifecycle

- Status: Accepted
- Date: 2026-12-25

## Context

Callbacks can submit events and invalidate state while a frame is executing.
If those requests were processed immediately, one frame could loop forever,
starve layout/paint, or produce order-dependent behavior.

## Decision

`FrameScheduler::run_frame` executes a fixed phase order:

1. **Input** — deliver a bounded snapshot of queued events.
2. **Animation** — invoke the animation callback.
3. **Compose** — reconcile the scheduled spec, if any.
4. **Layout** — apply a scheduled resize, recompute layout and hit scene.
5. **Paint** — invoke the paint callback.

Only requested phases run. At the start of input processing the scheduler
captures `min(queued_events, max_events_per_frame)`; events enqueued by
callbacks go to the next frame. The default budget is 64 events, configurable
with `FrameBudget`, with no fixed frame rate or timer in the scheduler.

Errors abort remaining phases. Work not yet executed stays pending, and the
scheduled spec is consumed only when its compose phase runs, so a subsequent
frame can submit a corrected spec and recover.

## Consequences

- Frame results report exactly which phases ran and what remains pending.
- Continuous event producers cannot starve other phases or block a frame.
- Behavior is reproducible in tests without wall-clock timing.
- A window adapter controls when `run_frame` is called; the scheduler never
  owns a platform event loop.
