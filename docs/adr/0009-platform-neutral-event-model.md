# ADR-0009: Platform-neutral event vocabulary

- Status: Accepted
- Date: 2026-12-25

## Context

Windowing adapters (winit on desktop, future WebAssembly targets) produce
platform-specific event types. If those types leaked into widgets or the
runtime, every widget would become platform-aware and synthetic tests would
require a real window.

## Decision

`zpui-input` owns a closed `Event` enum covering pointer motion, press,
release, enter, leave, cancel, key down/up, text input, focus in and focus out.
Every variant carries `EventMeta` with a monotonic timestamp chosen by the
adapter and a bitmask of Shift/Control/Alt/Meta modifiers. Keys are resolved to
ZPUI `Key` values before dispatch; text is committed separately from key
events so IME adapters do not need synthetic key presses.

Events are values with no platform handles. The runtime accepts them through
`Ui::submit_event`, which is equally usable from window adapters and tests.

## Consequences

- Widget code and the runtime never import winit or OS types.
- Meaningful headless tests can submit the exact events a platform would
  produce.
- Adapters must map platform key codes and timestamps into ZPUI values; that
  mapping remains a platform-specific responsibility.
- `Event` is `Clone` but not `Copy` because text input owns a `Box<str>`;
  dispatch borrows it rather than cloning per phase.
