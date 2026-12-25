# Status

## Cycle 1 — Stage 0 audit and Stage 1 foundation (current)

### Implemented features

- Cargo workspace with stable Rust (edition 2024), shared metadata, strict
  lints (`unsafe_code = "forbid"`, `missing_docs = "warn"`).
- `zpui-core`: logical-pixel geometry with hit testing and intersection,
  sRGBA color, key-path element identity, and a Taffy-backed style vocabulary
  with builders.
- `zpui-layout`: owned Taffy tree with node lifecycle, dirty tracking,
  deterministic flex/grid layout, intrinsic-size measure callback and
  GPU-free tests.
- `zpui-element`: immutable element specs, typed props, retained element tree,
  keyed reconciliation with stable identity and state lifecycle, and typed
  per-element state slots.
- `zpui-runtime`: headless `Ui` owning the element and layout trees, with
  `compose` → reconcile → layout, resize, rect lookup and a measure hook.
- Runnable `headless-counter` example showing state surviving recomposition.
- Architecture documents, roadmap, initial ADRs, changelog and CI workflow.

### Files and modules changed

- Root: `Cargo.toml`, `rustfmt.toml`, `README.md`, `ARCHITECTURE.md`,
  `ROADMAP.md`, `STATUS.md`, `CHANGELOG.md`, `.github/workflows/ci.yml`.
- `crates/zpui-core/`: `Cargo.toml`, `src/{lib,geometry,color,id,style}.rs`.
- `crates/zpui-layout/`: `Cargo.toml`, `src/lib.rs`.
- `crates/zpui-element/`: `Cargo.toml`, `src/{lib,spec,state,tree}.rs`.
- `crates/zpui-runtime/`: `Cargo.toml`, `src/lib.rs`,
  `tests/hybrid_pipeline.rs`.
- `examples/headless_counter/`: `Cargo.toml`, `src/main.rs`.
- `docs/adr/`: ADR-0001 through ADR-0008.

### Tests executed

| Command | Result |
| --- | --- |
| `cargo test --workspace` | 30 passed, 0 failed (core 9, layout 7, element 10, runtime integration 4) |
| `cargo clippy --workspace --all-targets -- -D warnings` | passed, no warnings |
| `cargo fmt --all -- --check` | passed |
| `cargo run -p headless-counter` | ran; three frames printed with state 1 → 2 → 3 and stable rects |

Local environment caveat: the active `stable-x86_64-pc-windows-msvc` toolchain
cannot link here because the MSVC C++ build tools are not installed and Git
Bash's GNU `link.exe` shadows the MSVC linker. Verification above used
`RUSTUP_TOOLCHAIN=1.99.1-x86_64-pc-windows-gnu`. CI runs stable on Windows,
Linux and macOS with proper linkers; CI itself has not been executed locally.

### Known limitations

- No windows, events, focus, input, accessibility, text shaping or GPU
  rendering. These are scheduled, not stubbed.
- Layout nodes are fully rebuilt on every composition; large trees will be
  slow. Correctness is established before incremental syncing.
- `available` space is a soft constraint: an auto-sized root shrinks to its
  content instead of filling the viewport.
- Element ids use FNV-1a; collisions are theoretically possible.
- Props allocate one `Arc` per spec with props.
- `set_available` only recomputes layout; it does not change a root's explicit
  size.

### Remaining technical debt

- Incremental layout synchronization and dirty-subtree scheduling.
- Property-based tests for reconciliation and key-path hashing.
- Benchmark harness for layout and reconciliation.
- Public API documentation pass and semver policy.
- Renderer abstraction and backend selection (ADR-0004).

### Next concrete implementation task

Stage 2: introduce an event-input boundary and hit testing over layout rects
so pointer and keyboard events can be routed to `ElementId`s without a window.
This is the prerequisite for focus management and widgets.
