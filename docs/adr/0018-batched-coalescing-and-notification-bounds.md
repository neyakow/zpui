# ADR-0018: Batched, coalesced and bounded notifications

- Status: Accepted
- Date: 2026-12-25

## Context

One logical operation often mutates several state values. Notifying per write
causes redundant recomposition, and callbacks that mutate state can otherwise
recurse without bound.

## Decision

- `StateStore::batch` groups writes; nesting is supported and only the
  outermost batch flushes. Invalidation flags are OR-merged.
- Within a batch (or during a notification drain), repeated changes to the
  same state coalesce into one queued event carrying the latest generation
  and the union of impacts. First-change order is preserved.
- Callbacks receive `&mut StateStore`. Mutations made during notification
  append events that are drained after the current event, not recursively.
  A new subscription does not see the event that created it.
- `set_notification_limit` bounds events drained per flush (default 256).
  Events beyond the limit remain pending and are drained by a later `flush`
  or `run_frame_with_state`; state changes are never discarded.

## Consequences

- Batching avoids repeated scheduling for the same dependency.
- Recursive callback chains cannot monopolize a frame.
- Notification order is deterministic and covered by tests.
- Callers that need unlimited notification must raise the explicit limit;
  they cannot rely on implicit recursion.
