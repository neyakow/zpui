# Status

## Cycle 2 — Stage 2 event & input infrastructure (current)

Cycle 1 (Stage 0 audit and Stage 1 foundation) is recorded in the
[CHANGELOG](CHANGELOG.md); its 30 tests were green before this cycle began.

### Implemented functionality

- New `zpui-input` crate: typed `Event` enum (pointer move/down/up/enter/leave/
  cancel, key down/up, text input, focus in/out), `EventMeta` (monotonic
  timestamp + Shift/Control/Alt/Meta), `Modifiers`, `Key`/`NamedKey`,
  `Phase`, `Dispatch<'_>` and `EventContext::stop_propagation`.
- Pure hit testing over a `HitScene` snapshot: reverse document order gives
  descendants and later siblings priority; bounds, inherited clipping,
  visibility and interactivity are enforced. Includes a deterministic
  property test over 2,000 generated scenes.
- `zpui-element` metadata additions: `focusable`, `interactive`, per-node
  `instance` tokens and reusable `path_to_into` for event paths. Existing
  builder-based construction remains source compatible.
- `zpui-runtime` integration: hit snapshot rebuilding on `new`/`compose`/
  `set_available`, `Ui::submit_event` for synthetic input, capture → target →
  bubble dispatch with cancellation, hover enter/leave synthesis, focus
  ownership with instance-token invalidation, focus traversal and keyboard
  routing to the focused element (or root when unfocused).
- Four new ADRs (0009–0012) and updated architecture/roadmap documentation.

### Architectural changes

```
platform adapter → zpui-input::Event → Ui::submit_event
                                        │
Ui::compose → reconcile → layout → HitScene → hit_test → ElementId
                                        │
                              focus/hover + dispatch path
```

`zpui-input` depends only on `zpui-core`. Event processing has no dependency on
rendering, windowing or GPU resources. Dispatch borrows the submitted event and
reuses path/traversal buffers.

### Files changed

- Root: `ARCHITECTURE.md`, `ROADMAP.md`, `STATUS.md`, `CHANGELOG.md`, `README.md`.
- New crate: `crates/zpui-input/` (`Cargo.toml`, `src/{lib,event,hit_test}.rs`).
- `crates/zpui-core/src/style.rs`: visibility/clipping helpers and builders.
- `crates/zpui-element/`: `src/spec.rs`, `src/tree.rs` (metadata, instances,
  path utility, tests).
- `crates/zpui-runtime/`: `Cargo.toml`, `src/{lib,focus,dispatch}.rs`,
  `tests/{input_and_focus,focus_runtime}.rs`.
- `docs/adr/0009` through `docs/adr/0012`.

### Tests executed and results

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0, no warnings |
| `cargo test --workspace` | exit 0; **57 passed, 0 failed** |

Breakdown: core 10, element 14, input 10, layout 7, runtime unit 1, runtime
integration 15 (`hybrid_pipeline` 4, `input_and_focus` 5, `focus_runtime` 6).
Coverage includes hit testing (nested, overlapping, clipped, hidden,
non-interactive), propagation order/cancellation, keyboard routing, focus
transitions/invalidation, stale ids and invalid focus requests.

Local environment caveat unchanged from Cycle 1: verification used
`RUSTUP_TOOLCHAIN=1.99.1-x86_64-pc-windows-gnu` because the active MSVC
toolchain cannot link here. CI has not been executed locally.

### Known limitations

- No platform adapter, window, GPU renderer, text shaping, clipboard or IME.
- Event handlers are registered once per `Ui` with `set_event_handler`; there
  is no per-element handler registration yet (dispatch carries `current`).
- No pointer capture, gestures, transforms or non-rectangular hit regions.
- `PointerEnter`/`PointerLeave` submitted externally are routed by hit test;
  hover changes are synthesized only by `PointerMoved`.
- Removing a focused element clears ownership; a `FocusOut` cannot be
  delivered to a target that no longer exists.
- Hit scene and layout nodes are rebuilt on every composition.
- No frame scheduler or shared application-level state stores yet.

### Remaining technical debt

- Incremental layout/hit-scene synchronization.
- Per-element event handlers and pointer capture.
- Property-based tests for reconciliation (hit testing now has one).
- Benchmark harness for dispatch and layout.
- API stability review and complete documentation pass.

### Next concrete implementation task

Implement the frame scheduler with explicit invalidation: a deterministic
frame loop that batches composition, layout and event delivery, so window
adapters and animation can attach without duplicating scheduling logic.
