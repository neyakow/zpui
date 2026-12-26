# ADR-0004: wgpu as the first graphics backend

- Status: Accepted; first offscreen backend implemented in Stage 5
- Date: 2026-12-25

## Context

The framework must support Vulkan, Direct3D 12, Metal and eventually WebGPU,
but the brief explicitly forbids implementing every backend at once. Exposing
backend types in the public API would make migration nearly impossible.

## Decision

- Define `zpui-renderer` as a backend-independent interface for devices,
  textures, pipelines, command batches, scissoring, frame scheduling,
  profiling hooks and device-loss reporting.
- Implement the first backend with wgpu, which provides one safe Rust API over
  Vulkan, DX12, Metal and WebGPU.
- Public ZPUI APIs will use ZPUI handles and error types only. wgpu types stay
  inside the backend crate.
- If a required capability is unavailable through wgpu, open a new ADR before
  introducing a native backend.

## Consequences

- One implementation covers all four initially requested targets; platform
  validation is still required.
- Renderer API design can proceed without backend-specific dependencies.
- wgpu's validation and synchronization model becomes the baseline for
  resource lifecycle rules.
- No rendering code exists in the current workspace; this ADR is a direction,
  not a completion claim.
