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

## Stage 1 — Foundation ✅

- [x] Cargo workspace with strict lints (`unsafe_code = "forbid"`).
- [x] `zpui-core`, `zpui-layout`, `zpui-element` and `zpui-runtime` foundation.
- [x] Headless compose → reconcile → layout pipeline and runnable example.
- [ ] Public API review and property-based tests for the reconciler.
- [ ] Incremental layout synchronization (currently a full rebuild).

## Stage 2 — Event & input infrastructure ✅

- [x] Platform-neutral typed events with metadata and modifiers.
- [x] Deterministic GPU-independent hit testing with clipping and stacking.
- [x] Three-phase capture/target/bubble dispatch with cancellation.
- [x] Focus ownership, traversal, invalidation and keyboard routing.
- [x] Headless synthetic input submission and deterministic tests.

## Stage 3 — Frame scheduler & invalidation ✅

- [x] Typed invalidation flags with fixed dependency propagation.
- [x] Deterministic phase order and bounded event processing.
- [x] Frame result reporting and pending-work tracking.
- [x] Resize, coalescing, error recovery and starvation tests.

## Stage 4 — Reactive application state ✅

- [x] Typed single-threaded `StateStore` with `State<T>` handles.
- [x] Optional `PartialEq` change detection and scoped subscriptions.
- [x] Nested batching, coalesced notifications and bounded draining.
- [x] Declared invalidation impact and cycle-free scheduler bridge.

## Stage 5 — Renderer abstraction & first wgpu backend ✅

- [x] Backend-neutral renderer interface, draw commands and validation.
- [x] Logical/physical coordinate and clipping semantics.
- [x] Real wgpu 26 offscreen backend with pipelines and scissor.
- [x] Paint-phase integration, resize, error reporting and no-op behavior.
- [x] Offscreen GPU verification with pixel assertions.

## Stage 6 — Text, typography & glyph rendering (current)

- [x] `zpui-text` with cosmic-text shaping, bidi and font fallback.
- [x] Typed font database, text style, layout metrics and cluster mapping.
- [x] Measurement cache integrated with the layout measure callback.
- [x] Bounded glyph atlas with eviction and texture updates.
- [x] Tinted textured quads and alpha blending in the wgpu backend.
- [x] CPU tests for Latin, Vietnamese, Arabic, Japanese and fallback.
- [x] GPU pixel tests for glyphs, multiple lines, updates and scaling.
- [x] Text position model with affinity, hit testing, caret and selection
      geometry, and navigation primitives (ADR-0027).
- [ ] Text editing model, clipboard and IME integration.
- [ ] Variable-font axis control and inline mixed-size spans.

## Stage 7 — Windowing and widgets

- [ ] Window lifecycle hooks and surface presentation (headless runtime intact).
- [ ] Clipboard and IME boundaries (keyboard vocabulary already exists).
- [ ] Core widgets: Button, Label, TextInput, Checkbox, RadioButton, Dropdown,
      ScrollView, VirtualList, TreeView, DataGrid, Tabs, Dialog, Menu, Tooltip,
      SplitView.
- [ ] Accessibility tree and AccessKit adapter (ADR-0007).

## Stage 8 — Advanced systems

- [ ] Dedicated animation subsystem driven by the frame scheduler.
- [ ] Docking, node graph, property inspector, code editor integration,
      timeline, color picker.
- [ ] Devtools: tree inspector, layout overlay, profiling UI.

## Stage 9 — Hardening

- [ ] Stress, memory and regression tests.
- [ ] Platform compatibility matrices (Windows, Linux, macOS).
- [ ] Performance benchmarks with documented, reproducible numbers.
- [ ] API stability review and semver policy.
- [ ] Complete public API documentation.

## Ordering rationale

Layout and headless composition come first because they are fully testable
without a GPU. Scheduling defines when work happens; application state feeds
that scheduler through explicit invalidation. Rendering and typography follow
once those phases are stable. Windowing, widgets and advanced systems build on
the completed core.
