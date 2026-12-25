# ADR-0002: Taffy as the layout engine foundation

- Status: Accepted
- Date: 2026-12-25

## Context

ZPUI needs flexbox, grid, absolute positioning, intrinsic sizing, min/max
constraints, percentages, nesting and custom primitives. Layout must be
deterministic and testable without a GPU. Implementing mature CSS algorithms
from scratch would consume the project's early budget and add correctness risk.

## Decision

Use Taffy 0.17 as the layout algorithm provider:

- `zpui-core::style` re-exports Taffy's style model under ZPUI names with small
  builders; it does not wrap every field.
- `zpui-layout` owns a `TaffyTree`, maps ZPUI sizes/rects to Taffy types and
  exposes explicit node lifecycle and dirty tracking.
- Text and other custom content use the `compute_with_measure` callback; Taffy
  handles constraints and positioning around the measured content.
- Any future custom layout primitive must first be attempted as a measure
  function or composition of existing algorithms.

## Consequences

- Grid, flexbox and absolute positioning are available immediately with
  verified deterministic tests.
- Taffy's semantics become visible in ZPUI's style API; breaking upstream
  releases require an ADR-worthy migration decision.
- Available space is a soft constraint: auto-sized roots shrink-wrap content.
  Explicit root sizes are required to fill a viewport until windowing defines
  a stronger policy.
- Taffy 0.17's opaque style types use associated constructors such as
  `Dimension::length`; callers should use the helpers in `zpui-core::style`.
