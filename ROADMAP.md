# ZPUI roadmap

Stages are checked against architectural evidence, not dates. A stage is done
only when its deliverables are implemented and tested; see
[STATUS.md](STATUS.md) for the current verified state.

## Stage 0 — Repository audit and architecture ✅

- [x] Inspected repository: empty scaffold (README stub, LICENSE, .gitignore).
- [x] Verified toolchain and crates.io availability.
- [x] Defined subsystem boundaries and dependency direction.
- [x] Established initial ADRs.
- [x] Identified technical risks.
- [x] Wrote this roadmap.

## Stage 1 — Foundation (in progress)

- [x] Cargo workspace, stable edition, lints including `unsafe_code = "forbid"`.
- [x] `zpui-core`: geometry, color, identity, style vocabulary.
- [x] `zpui-layout`: Taffy engine, custom measure hook, invalidation.
- [x] `zpui-element`: element specs, retained tree, keyed reconciliation,
      per-element typed state.
- [x] `zpui-runtime`: headless compose → reconcile → layout pipeline.
- [x] Runnable headless example and cross-crate integration tests.
- [ ] Public API review and property-based tests for the reconciler.
- [ ] Incremental layout synchronization (currently a full rebuild).

## Stage 2 — Event & input infrastructure (in progress)

- [x] Platform-neutral typed event model with metadata and modifiers.
- [x] Deterministic, GPU-independent hit testing with clipping and stacking.
- [x] Three-phase capture/target/bubble dispatch with cancellation.
- [x] Focus ownership, traversal, invalidation and keyboard routing.
- [x] Headless synthetic event submission and deterministic integration tests.
- [ ] Frame scheduler with explicit invalidation.
- [ ] Shared application-level state stores with change notifications.
- [ ] Window lifecycle hooks (headless runtime remains intact).
- [ ] Tests for retained and immediate composition under the same scheduler.

## Stage 3 — Layout and rendering

- [ ] Stable renderer interface (resources, pipelines, batches, scissoring).
- [ ] First functional backend (wgpu; see ADR-0004).
- [ ] Primitive geometry rendering, clipping and frame scheduling hooks.
- [ ] Text subsystem integration through the runtime measure handler.
- [ ] GPU profiling hooks and device-loss handling.
- [ ] Benchmarks for layout and command generation.

## Stage 4 — Interaction and widgets

- [ ] Clipboard and IME boundaries (pointer/keyboard vocabulary already exists).
- [ ] Core widgets: Button, Label, TextInput, Checkbox, RadioButton, Dropdown,
      ScrollView, VirtualList, TreeView, DataGrid, Tabs, Dialog, Menu, Tooltip,
      SplitView.
- [ ] Accessibility tree and AccessKit adapter (ADR-0007).
- [ ] Text selection and cursor geometry.

## Stage 5 — Advanced systems

- [ ] Animation subsystem driven by the frame scheduler.
- [ ] Docking, node graph, property inspector, code editor integration,
      timeline, color picker.
- [ ] Devtools: tree inspector, layout overlay, profiling UI.

## Stage 6 — Hardening

- [ ] Stress, memory and regression tests.
- [ ] Platform compatibility matrices (Windows, Linux, macOS).
- [ ] Performance benchmarks with documented, reproducible numbers.
- [ ] API stability review and semver policy.
- [ ] Complete public API documentation.

## Ordering rationale

Layout and headless composition come first because they are fully testable
without a GPU and determine the shape of every later subsystem. Rendering and
windowing follow once element identity, state lifetime and layout output are
stable. Advanced widgets never block the runtime.
