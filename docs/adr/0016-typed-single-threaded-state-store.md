# ADR-0016: Typed, single-threaded state store

- Status: Accepted
- Date: 2026-12-25

## Context

Widgets and application code need shared, typed state with change detection.
Per-element `StateSlots` already cover widget-local state, but they are tied to
an element instance and cannot serve application-level values. Wrapping every
value in `Arc<Mutex<T>>` would add synchronization cost and complexity without
a demonstrated cross-thread requirement. Requiring `Clone` on every state type
would exclude large or non-cloneable domain values.

## Decision

- Add `zpui-state`, which depends only on `zpui-core`.
- `StateStore` owns all values and subscriptions; `State<T>` is a typed,
  `Copy` handle carrying only an id and `PhantomData`. Handles contain no
  reference to the store.
- Reads (`read`) and writes (`set`, `update`) go through the owning store.
  `update` receives `&T` and returns `T`, so no `Clone` bound is needed.
- `create` notifies on every write. `create_tracked` uses `PartialEq` for
  change detection and is available only for types that opt in.
- `Invalidation` moved from `zpui-runtime` to `zpui-core` and is re-exported
  from the runtime, so state and scheduling share one vocabulary without a
  crate cycle.
- The initial store is explicitly **single-threaded** (`!Sync`). Cross-thread
  notification is future work with a narrow adapter, not an embedded mutex.

## Consequences

- State types need neither `Clone` nor `Send`/`Sync`; stores are independent
  values with no global singleton.
- Read/write requires `&mut StateStore`; this makes state ownership explicit
  and avoids interior-mutability surprises.
- `Invalidation` users can still import `zpui_runtime::Invalidation`.
- Thread-safe state sharing will require a separate design and ADR.
