# ADR-0019: Scheduler integration without a crate cycle

- Status: Accepted
- Date: 2026-12-25

## Context

State changes must reach `FrameScheduler::Invalidation` automatically, but
`Invalidation` originally lived in the runtime and the runtime must not depend
on a state crate that depends back on it.

## Decision

- `Invalidation` is a core vocabulary type; the runtime re-exports it for API
  compatibility (`zpui_runtime::Invalidation`).
- `zpui-state` depends on core only. `zpui-runtime` depends on both; no cycle
  exists.
- `FrameScheduler::run_frame_with_state(&mut Ui, &mut StateStore)` performs,
  in order: prune stale element subscriptions, drain notifications, take
  accumulated invalidation into the scheduler, then run the normal frame.
- `FrameScheduler::run_frame` remains unchanged for callers that do not use
  the store. State impact is declared per state at creation and is not
  hardcoded to full composition/layout.

## Consequences

- Platform adapters can own `{ Ui, FrameScheduler, StateStore }` without any
  global state.
- Paint-only state changes trigger paint only; layout-affecting values trigger
  layout; animation values trigger the animation phase.
- Frames still execute in the deterministic order established in ADR-0014.
- Integrations that bypass `run_frame_with_state` must flush the store and
  transfer invalidation themselves.
