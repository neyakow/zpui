# ADR-0006: winit for windowing and raw input events

- Status: Accepted; implementation deferred to Stages 6–7
- Date: 2026-12-25

## Context

Windows, Linux and macOS need a mature event loop, surface creation, DPI
handling and raw pointer/keyboard events. Writing three native event loops
before the UI model is stable would couple the runtime to platform details.

## Decision

- Use winit for window creation, surface callbacks and input events on
  desktop platforms.
- Translate winit events into ZPUI-owned events in `zpui-window`/`zpui-input`;
  do not expose winit types above that boundary.
- Keep clipboard, IME and accessibility platform behavior behind narrow
  traits.
- WebAssembly/WebGPU is deferred to a separately validated platform
  implementation; the headless runtime must not assume a native event loop.

## Consequences

- Desktop platform work is reduced to adapters and behavior tests.
- Frame scheduling can call the existing `Ui::compose` without changing the
  composition model.
- winit's event semantics (including DPI changes) become the baseline for
  resize behavior; the runtime currently only recomputes layout.
