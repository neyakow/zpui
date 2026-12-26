# ADR-0020: Backend-independent draw model

- Status: Accepted
- Date: 2026-12-25

## Context

The runtime and UI state must never depend on a graphics API. At the same
time, backends need enough structure to batch work and validate commands.
Exposing wgpu types in a shared crate would couple every future backend and
make the headless runtime GPU-dependent.

## Decision

New `zpui-renderer` crate depends only on `zpui-core`:

- `DrawCommand` supports `FillRect`, `Border`, `TexturedQuad`, `PushClip` and
  `PopClip`; `DrawList` preserves insertion order and has explicit validation.
- Coordinates are logical `f32` pixels with a top-left origin, x right and y
  down. `Viewport` adds a device scale factor; `to_physical_rect` rounds edges
  to whole physical pixels and clips to the viewport.
- Colors remain `zpui_core::Color` (sRGBA8) and are converted to normalized
  floats by backends. Colors are not gamma-adjusted by the command model.
- `Renderer` is an object-safe trait with explicit frame lifecycle, resource
  creation/destruction and backend-neutral `RenderError`.
- Textures are RGBA8 and UVs are normalized with a top-left origin. No text,
  vector paths, transforms or animation are part of the command model.

## Consequences

- CPU-only tests validate ordering, clipping and coordinate conversion without
  a GPU.
- Backends translate once from ZPUI commands to their native API.
- Ordered clip push/pop is a hard contract; unbalanced lists are rejected
  before submission.
- More complex primitives require extending the command enum with an ADR.
