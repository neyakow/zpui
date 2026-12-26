# ADR-0022: Renderer integration through the paint phase

- Status: Accepted
- Date: 2026-12-25

## Context

The scheduler already runs a paint phase for `NEEDS_PAINT`. Rendering must not
be performed on no-op frames, and rendering errors must abort/report rather
than be swallowed. The renderer lifecycle must stay separate from `Ui` tree
ownership.

## Decision

- `FrameScheduler` owns an optional `Box<dyn Renderer>` and an optional
  draw-list provider `FnMut(&Ui, &Viewport) -> Result<DrawList, RenderError>`.
- The provider and renderer are invoked only inside the existing paint phase,
  after the older paint callback, and only when `NEEDS_PAINT` is in the frame's
  work set.
- The logical viewport comes from `Ui::available()` plus a scheduler scale
  factor; physical size changes trigger `Renderer::resize` before frame
  acquisition.
- Draw lists are validated by their provider/backend; errors become
  `UiError::Render`, abort remaining phases and retain pending work for
  recovery.
- `FrameResult.rendered` reports actual renderer submission separately from
  the paint phase flag.

## Consequences

- No-op frames perform zero renderer work; paint-only state changes render
  without composition or layout.
- Headless `run_frame` callers that install no renderer are unaffected.
- Window adapters own `{ Ui, FrameScheduler, StateStore }` and supply the
  renderer; `Ui` still knows nothing about graphics.
- The draw provider is the current attachment point for a future widget
  painting layer.
