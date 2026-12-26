# ADR-0023: GPU batching and resource lifetime

- Status: Accepted
- Date: 2026-12-25

## Context

Naive renderers allocate a vertex buffer per rectangle, rebuild bind groups
per frame and read pixels back every frame. Those patterns defeat GPU-native
rendering and are difficult to remove later.

## Decision

- The wgpu backend keeps two reusable vertex buffers (solid and textured),
  grown by powers of two only when needed and never per rectangle.
- The CPU encoder groups consecutive commands with the same pipeline, texture
  and scissor into contiguous draw ranges. Ordering is preserved across
  pipeline switches.
- Textures and user buffers are keyed by monotonically generated handles and
  live until explicitly destroyed or the renderer is dropped. Texture views
  are kept alive alongside bind groups.
- Uniform data is updated once per frame; frame completion submits once and
  never blocks. Pixel readback is an explicit backend-only operation.
- Device-loss recovery is not attempted: losing the device requires dropping
  and recreating the renderer with all its resources.

## Consequences

- Command encoding is deterministic and unit-tested on the CPU.
- Resource growth is bounded by actual draw size; caches are explicit.
- No benchmark numbers are claimed; optimization beyond this baseline needs
  measurements.
- Future profiling hooks and device-loss recovery need new ADRs.
