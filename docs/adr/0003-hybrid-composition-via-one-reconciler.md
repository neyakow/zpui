# ADR-0003: Hybrid composition converges on one element tree

- Status: Accepted
- Date: 2026-12-25

## Context

Retained mode gives persistent state, incremental updates and predictable
event propagation. Immediate mode is useful for debug overlays and ephemeral
tools. Two separate trees or renderers would duplicate state, hit testing and
rendering logic, and would make accessibility inaccurate.

## Decision

- Both modes produce the same immutable `ElementSpec` tree.
- `Ui::compose` is the only entry point. Retained callers invoke it when data
  changes; immediate callers invoke it every frame.
- `ElementTree::reconcile` matches children by sibling key. Unkeyed children
  are positional. Same key and kind update in place, preserving `StateSlots`;
  a kind change replaces the node and its subtree; missing keys are dropped.
- Duplicate named keys are a `ReconcileError`; they are never silently
  resolved.
- `ElementId` is derived from the key path, so identity does not depend on
  addresses or on frame order.

## Consequences

- One runtime, one layout tree and (later) one renderer consume composition
  from either mode.
- State lifetime is explicit and testable; reordering keyed children preserves
  state.
- Immediate-mode callers must accept spec allocation costs; this is acceptable
  until measurements justify caching.
- Callers must supply stable, unique keys for dynamic lists. Positional keys
  intentionally destroy state on reordering.
- Changing a component's Rust type resets its state even when its key stays.
