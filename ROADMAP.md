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
- [x] Retained/immediate composition tested through one runtime.

## Stage 3 — Frame scheduler & invalidation ✅

- [x] Typed invalidation flags with fixed dependency propagation.
- [x] Deterministic phase order: input → animation → compose → layout → paint.
- [x] Bounded event processing; newly queued events deferred to next frame.
- [x] Invalidation raised during a frame deferred to next frame.
- [x] Frame result reporting and pending-work tracking.
- [x] Animation/compose/paint callbacks as integration points.
- [x] Resize, coalescing, error recovery and starvation tests.

## Stage 4 — Reactive application state ✅

- [x] Typed single-threaded `StateStore` with `State<T>` handles and no `Clone`
      requirement for values.
- [x] Optional `PartialEq`-based change detection; unaffected states do not
      notify.
- [x] Subscription tokens with unsubscribe, clear, weak liveness and
      element-instance ownership.
- [x] Batching with nested batches, per-state coalescing and bounded
      notification draining.
- [x] Declared invalidation impact per state and cycle-free scheduler bridge.
- [x] Unit, property and frame integration tests.
- [ ] Selective cross-thread state notification adapter.

## Stage 5 — Renderer abstraction & first wgpu backend (current)

- [x] Backend-neutral renderer interface, draw commands and validation.
- [x] Logical/physical coordinate and clipping semantics.
- [x] First real backend: wgpu 26 offscreen target with pipelines and scissor.
- [x] Solid rectangles, borders, textured quads and ordered drawing.
- [x] Paint-phase integration, resize, error reporting and no-op behavior.
- [x] Offscreen GPU verification with pixel assertions.
- [ ] Text subsystem integration through the runtime measure handler.
- [ ] Window surface/presentation and device-loss recovery.
- [ ] GPU profiling hooks and rendering benchmarks.

## Stage 6 — Interaction and widgets

- [ ] Window lifecycle hooks (headless runtime remains intact).
- [ ] Clipboard and IME boundaries (keyboard vocabulary already exists).
- [ ] Core widgets: Button, Label, TextInput, Checkbox, RadioButton, Dropdown,
      ScrollView, VirtualList, TreeView, DataGrid, Tabs, Dialog, Menu, Tooltip,
      SplitView.
- [ ] Accessibility tree and AccessKit adapter (ADR-0007).
- [ ] Text selection and cursor geometry.

## Stage 7 — Advanced systems

- [ ] Dedicated animation subsystem driven by the frame scheduler.
- [ ] Docking, node graph, property inspector, code editor integration,
      timeline, color picker.
- [ ] Devtools: tree inspector, layout overlay, profiling UI.

## Stage 8 — Hardening

- [ ] Stress, memory and regression tests.
- [ ] Platform compatibility matrices (Windows, Linux, macOS).
- [ ] Performance benchmarks with documented, reproducible numbers.
- [ ] API stability review and semver policy.
- [ ] Complete public API documentation.

## Ordering rationale

Layout and headless composition come first because they are fully testable
without a GPU. Scheduling defines when work happens; application state then
feeds that scheduler through explicit invalidation without creating a crate
cycle. Rendering and windowing follow once those phases are stable. Advanced
widgets never block the runtime.
