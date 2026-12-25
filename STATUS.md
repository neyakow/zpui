# Status

## Cycle 4 — Stage 4 reactive application state (current)

Cycles 1–3 are summarized in [CHANGELOG.md](CHANGELOG.md); the workspace had
71 passing tests before this cycle began.

### Implemented functionality

- New `zpui-state` crate: `StateStore` owns typed values; `State<T>` is a
  `Copy` handle with no value cloning. `read`, `set` and `update` require the
  owning store; no `Clone`, `Send` or `Sync` bound is imposed on values.
- `create_tracked` opts into `PartialEq` change detection; `create` notifies on
  every write. Unchanged states produce no notification or invalidation.
- Subscriptions: `subscribe`, consuming `unsubscribe`, `clear_subscriptions`,
  weak liveness tokens invalidated by store drop, and element-instance owners
  pruned against the live element tree.
- Batching: nested batches, OR-merged invalidation, per-state notification
  coalescing with first-change order, mutations during notification drained
  after the current event, and an explicit per-flush notification limit.
- `Invalidation` moved to `zpui-core` and re-exported from the runtime,
  removing the potential crate cycle. `FrameScheduler::run_frame_with_state`
  prunes owners, drains notifications, applies invalidation and runs the
  normal deterministic frame.
- ADRs 0016–0019 and updated architecture/roadmap documentation.

### Architectural changes

```
 application state ─► StateStore ──flush──► Invalidation ─► FrameScheduler
                            ▲                     │
             element id + instance tokens   run_frame_with_state
```

`zpui-state` depends only on `zpui-core`; `zpui-runtime` depends on both. The
store is single-threaded (`!Sync`) and there is no global singleton.

### Files changed

- Root: `ARCHITECTURE.md`, `ROADMAP.md`, `STATUS.md`, `CHANGELOG.md`, `README.md`.
- New crate `crates/zpui-state/`: `Cargo.toml`, `src/{lib,types,store}.rs`,
  `tests/state_store.rs` (10 tests).
- `crates/zpui-core/`: new `src/invalidation.rs` with moved flag type and tests.
- `crates/zpui-runtime/`: `Cargo.toml`, `src/frame.rs` (state bridge),
  `src/lib.rs` (re-export), new `tests/state_integration.rs` (5 tests).
- `docs/adr/0016`–`0019`; stage references and ADR-0013 updated.

### Tests executed and results

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0, no warnings |
| `cargo test --workspace` | exit 0; **86 passed, 0 failed** |

New coverage: typed reads/writes without `Clone`, independent stores, equality
detection, multiple subscribers, unsubscribe/clear, token invalidation on
store drop, nested batches, deterministic order, mutations during notification,
notification limits, invalidation mapping, element-owner pruning, repeated
tracked updates (property test), and frame integration for compose/layout/paint
impacts.

Local environment caveat unchanged: verification used
`RUSTUP_TOOLCHAIN=1.99.1-x86_64-pc-windows-gnu` because the active MSVC
toolchain cannot link here. CI has not been executed locally.

### Known limitations

- The store is single-threaded; no cross-thread notification adapter exists.
- Callbacks receive `&mut StateStore`, so they can mutate state while a
  notification is in progress; such events are bounded and deferred, but
  reentrant subscription changes take effect at the next drain.
- Element subscriptions are pruned at frame start; an element removed during
  the same frame has its subscriptions pruned on the following frame.
- `read` and writes require `&mut StateStore`; no shared borrowed view of a
  value is provided yet.
- No widget layer, renderer, window, text, clipboard or IME.
- Composition still implies a full layout rebuild.

### Remaining technical debt

- Selective cross-thread state sharing with documented invariants.
- Incremental layout/style diffing and per-element event handlers.
- Benchmark harness for state notifications and frame scheduling.
- API stability review and complete documentation pass.

### Next concrete implementation task

Define the backend-independent renderer interface (`zpui-renderer`) and attach
it to `FrameScheduler`'s paint callback, then implement the first wgpu backend
(Stage 5).
