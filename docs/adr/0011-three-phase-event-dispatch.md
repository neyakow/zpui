# ADR-0011: Three-phase event dispatch

- Status: Accepted
- Date: 2026-12-25

## Context

Widget libraries need ancestors to observe events before and after the target
(for example, shortcut handling and hover tracking). A single callback at the
target cannot express ordering or cancellation predictably.

## Decision

- Dispatch visits the target's path three times: capture (root → parent),
  target, bubble (parent → root).
- The event is borrowed for the whole dispatch. A `Dispatch<'_>` value carries
  the event, phase, original target and currently visited element.
- Handler invocation goes through one `Ui::set_event_handler` callback. Widget
  local handlers can be layered on top later by filtering on `current`, without
  changing event types or phases.
- `EventContext::stop_propagation` ends dispatch after the current invocation.
  Each event gets a fresh context, so cancelled events do not poison later ones.
- The runtime keeps a reusable path buffer and fills it with
  `ElementTree::path_to_into`, avoiding per-event allocations in the steady
  state. Invalid or stale targets are rejected before any handler runs.

## Consequences

- Propagation order is fully testable with synthetic events and recorded
  `(phase, current, event)` triples.
- Stopping propagation is explicit and local to one event.
- Detached elements receive no events; callers can detect this via the boolean
  returned by `submit_event`.
- Per-element handler registration remains future work; today's callback is
  intentionally global but carries enough information to route to widgets.
