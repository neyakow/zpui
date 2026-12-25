# ADR-0012: Focus ownership with instance tokens

- Status: Accepted
- Date: 2026-12-25

## Context

`ElementId` is derived from a key path and is deliberately stable. A widget
replaced by a different component at the same key keeps that id. If focus were
stored as an id alone, the new widget would silently inherit focus from the old
one.

## Decision

- Every live `ElementNode` has an `instance` counter that changes whenever a
  new occupant is created for its key path and survives in-place updates.
- Focus ownership stores `(ElementId, instance)`. Reconciliation invalidates
  focus when the id is gone, the occupant changed, or the node is no longer
  focusable.
- `request_focus` rejects unknown and non-focusable ids and emits `FocusOut`
  then `FocusIn` notifications through the normal dispatch path.
- Keyboard and text events target the focused element; without focus they
  target the root so global shortcuts remain possible.
- `focus_next`/`focus_previous` traverse visible focusable nodes in document
  order with wrap-around, using a reusable buffer.
- Pointer down on a focusable element requests focus; pointer down elsewhere
  does not clear focus.

## Consequences

- Focus survives keyed reordering and style/property updates, but never
  survives a component replacement.
- Removing a focused element clears ownership; no `FocusOut` can be delivered
  to a detached target, which is documented behavior.
- Focus management depends only on the element tree, never on a window or
  graphics backend.
- Accessibility focus announcements can consume the same `FocusIn`/`FocusOut`
  events when that subsystem lands.
