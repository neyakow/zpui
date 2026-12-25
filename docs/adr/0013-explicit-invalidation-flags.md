# ADR-0013: Explicit invalidation flags with fixed dependency rules

- Status: Accepted
- Date: 2026-12-25

## Context

A UI runtime needs to know what work is stale without recomputing everything on
every frame. Implicit "something changed" flags either cause redundant layout
and paint, or miss required updates. Callback code also needs to request work
without re-entering the current frame.

## Decision

`zpui_core::invalidation::Invalidation` (re-exported as
`zpui_runtime::Invalidation`) is a small bit set: `NEEDS_INPUT`,
`NEEDS_COMPOSE`, `NEEDS_LAYOUT`, `NEEDS_PAINT` and `NEEDS_ANIMATION`.

Dependency expansion is fixed and testable:

- compose → layout → paint
- layout → paint
- animation → paint
- input implies no visual work

Flags from independent sources coalesce with bitwise OR. Invalidation raised
by a callback is stored for the **next** frame, never processed in the frame
that produced it. This prevents invalidation loops while keeping the rule
deterministic.

Composition always implies layout in this first implementation: ZPUI does not
yet diff style trees, so treating every composition as layout-affecting is the
conservative correct choice. Paint-only changes use `NEEDS_PAINT` and skip
composition and layout entirely.

## Consequences

- No-op frames perform no work; paint-only changes do not recompose.
- The dependency rules have direct unit and property tests.
- Composition of prop-only changes currently redoes layout; optimizing this
  requires a documented style-diff mechanism, not a flag tweak.
- Input delivery alone produces a frame result without visual work.
