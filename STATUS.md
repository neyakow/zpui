# Status

## Cycle 3 — Stage 3 frame scheduler & invalidation (current)

Cycles 1–2 are summarized in [CHANGELOG.md](CHANGELOG.md); the workspace had
57 passing tests before this cycle began.

### Implemented functionality

- `zpui-runtime::Invalidation`: five typed flags (`NEEDS_INPUT`,
  `NEEDS_COMPOSE`, `NEEDS_LAYOUT`, `NEEDS_PAINT`, `NEEDS_ANIMATION`) with fixed
  dependency propagation and bitwise coalescing.
- `FrameScheduler`: backend-independent owner of the event queue, pending
  spec/resize, event budget, frame counter and frame callbacks. `run_frame`
  drives input → animation → compose → layout → paint deterministically.
- Bounded input: each frame processes only a snapshot of `min(queued, budget)`
  events (default 64). Events queued by callbacks are processed next frame.
- Callback invalidation and event submission are deferred to the next frame,
  preventing loops and starvation. Frame results report executed phases,
  pending work, processed events and remaining queue size.
- `FrameContext` gives animation/compose/paint/event callbacks a typed way to
  invalidate and queue events; the paint callback is the future renderer
  attachment point. No renderer or window was added.
- Immediate `Ui::compose`, `Ui::submit_event` and `Ui::set_available` remain
  source compatible and now share the scheduler's internal phase helpers.
- ADRs 0013–0015 and updated architecture/roadmap documentation.

### Architectural changes

```
 platform adapter ─► Event ─► FrameScheduler::queue_event
                                  │
                    run_frame(&mut Ui):
                    input → animation → compose → layout → paint
                                  │
                     Ui owns tree / layout / hit scene / focus
```

`FrameScheduler` is a separate value owned by an adapter; it borrows `Ui` only
during a frame. It has no windowing, timer or graphics dependency.

### Files changed

- Root: `ARCHITECTURE.md`, `ROADMAP.md`, `STATUS.md`, `CHANGELOG.md`, `README.md`.
- `crates/zpui-runtime/src/frame.rs` (new): invalidation, budget, context,
  scheduler, unit and property tests.
- `crates/zpui-runtime/src/dispatch.rs`: frame-aware observer path; existing
  direct dispatch preserved.
- `crates/zpui-runtime/src/lib.rs`: phase helpers (`apply_spec`,
  `apply_available`, `rebuild_layout`) and frame API re-exports.
- `crates/zpui-runtime/tests/frame_scheduler.rs` (new): 11 integration tests.
- `docs/adr/0013`–`0015`; stage references in older ADRs updated.

### Tests executed and results

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0, no warnings |
| `cargo test --workspace` | exit 0; **71 passed, 0 failed** |

New coverage: no-op frames, paint-only invalidation, compose propagation to
layout/paint, coalescing, invalidation raised in composition, events queued
during dispatch, per-frame event budgets, continuous enqueueing, deterministic
phase order, resize, error recovery and repeated frames. A 512-case property
test checks normalization invariants.

Local environment caveat unchanged: verification used
`RUSTUP_TOOLCHAIN=1.99.1-x86_64-pc-windows-gnu` because the active MSVC
toolchain cannot link here. CI has not been executed locally.

### Known limitations

- No platform adapter, window, GPU renderer, text shaping, clipboard or IME.
- `Ui::compose` still rebuilds the entire layout tree; composition always
  invalidates layout even for prop-only changes.
- The event budget bounds work per frame, not queue memory; producers must
  avoid unbounded enqueueing.
- Animation is a phase callback, not a full animation subsystem.
- No timer or frame-rate policy exists; adapters decide when to call
  `run_frame`.
- Shared application-level state stores with change notifications are not
  implemented.

### Remaining technical debt

- Incremental layout/hit-scene synchronization and style-level diffing.
- Application state stores wired to invalidation flags.
- Per-element event handlers and pointer capture.
- Benchmark harness for dispatch, layout and frame scheduling.
- API stability review and complete documentation pass.

### Next concrete implementation task

Implement a shared application-level state store with typed change
notifications that feed `Invalidation` automatically, so widgets and callbacks
do not have to invalidate manually after every state mutation.
