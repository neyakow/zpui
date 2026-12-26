# ADR-0021: wgpu 26 offscreen backend first

- Status: Accepted; first backend implemented in Stage 5
- Date: 2026-12-25

## Context

ZPUI needs a real GPU backend, but no window system exists yet. Surface
creation would require platform handle plumbing that belongs to the windowing
stage. Graphics dependencies must stay out of core, runtime and state.

## Decision

- `backends/wgpu` (`zpui-wgpu`) depends on `zpui-renderer`, wgpu 26 and
  pollster/bytemuck helpers; nothing depends back on the backend.
- wgpu 26 is used because it supports the workspace MSRV (Rust 1.85); wgpu 31
  requires 1.87.
- Adapter selection prefers a high-performance adapter and accepts any adapter
  wgpu exposes; device/limits failures become typed `RenderError`s.
- The first render target is an offscreen RGBA8 texture. Surface configuration
  and presentation are deferred to the windowing stage.
- Two real WGSL pipelines render solid quads and textured quads. Borders are
  decomposed into four solid quads. Scissor rectangles implement clip regions.
- `read_pixels` performs explicit copy/map readback for tests; it is never
  called by frame completion.

## Consequences

- Real GPU rendering is verifiable headlessly with pixel assertions.
- No window or event loop dependency is introduced.
- Offscreen-only means resizing means recreating a texture, not a swapchain.
- Device-loss recovery and profiling hooks remain future work.
