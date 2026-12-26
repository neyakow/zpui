# ZPUI architecture

This document describes the architecture as it exists **now** and the
boundaries that future subsystems must respect. Decisions with long-term
consequences are recorded in [docs/adr/](docs/adr/).

## 1. Principles

- Rust stable, explicit ownership, no global mutable UI state.
- GPU-native rendering behind a backend-independent interface.
- One hybrid UI model: retained and immediate modes converge on one tree.
- Strict boundaries between description, state, reconciliation, layout,
  interaction and rendering.
- Correctness and testability before performance optimizations.

## 2. Current topology

```
 application / widget code
      │  compose(ElementSpec)
      ▼
 zpui-runtime ──owns──► zpui-element: ElementTree
      │  │                 │  keyed reconciliation
      │  │                 ▼  ElementNode (state, focusability, instance)
      │  ├────owns────► zpui-layout ──► taffy ──► Rect
      │  └────builds──► zpui-input: HitScene ──► ElementId
      │                        ▲
      └──── focus / hover ────┘

 platform adapter ──► Event ──► FrameScheduler::queue_event
                                  │
                    run_frame(&mut Ui):
                    input → animation → compose → layout → paint
                                                  │
                       DrawList provider ───► Renderer (paint phase only)
                                ▲
                   zpui-text glyph quad commands

 application state ─► StateStore ──flush──► Invalidation ─► FrameScheduler
                            ▲                     │
             element id + instance tokens   run_frame_with_state
```

`Ui::submit_event`, `Ui::compose` and `Ui::set_available` remain immediate
entry points; scheduled operations call the same internal phase helpers.

Dependency direction (arrows point at dependencies):

```
zpui-core  ◄── zpui-element ──► zpui-runtime ──► zpui-widgets (planned)
    ▲             ▲                   ▲
    │             │                   └──► zpui-input
    │             └──────────┐                │
zpui-layout ─────────────────┘                └──► zpui-core

zpui-state ─────────────────► zpui-core
zpui-runtime ──────────────► zpui-state
zpui-renderer ──────────────► zpui-core
zpui-runtime ──────────────► zpui-renderer
zpui-wgpu (backends/wgpu) ─► zpui-renderer
zpui-text ─────────────────► zpui-core / zpui-layout / zpui-renderer / zpui-input
zpui-accessibility (planned) ──► zpui-core
```

Rules:

1. `zpui-core` depends only on small vocabulary crates (currently Taffy's
   style types). It must not depend on any runtime subsystem.
2. Element description must not depend on layout computation, rendering or
   windowing. It may use style vocabulary from `zpui-core`.
3. Layout depends on vocabulary only; it must never read the element tree.
4. The runtime is the only component that owns both trees. It is headless.
5. Graphics backends implement `zpui-renderer::Renderer`; wgpu types stay
   inside `backends/wgpu` and never leak into core/runtime/state.
6. Crates are added when the subsystem exists, not as empty placeholders.
7. Input vocabulary and hit testing are pure and GPU-independent; the runtime
   is the only component that joins input state to the element tree.
8. Frame scheduling lives in the runtime crate but is a separate value
   (`FrameScheduler`); it owns no window, timer or GPU resource.
9. `zpui-state` depends only on `zpui-core`. The runtime bridges state to
   scheduling; state never depends on the runtime (no crate cycle).
10. The initial state store is single-threaded and has no global singleton.

## 3. Hybrid composition model

Both composition styles produce `ElementSpec` values:

- **Retained mode:** applications keep their own state, rebuild specs when data
  changes and call `Ui::compose`.
- **Immediate mode:** applications rebuild the spec tree on every frame and
  call the same `Ui::compose`.

`ElementTree::reconcile` is the single convergence point:

- Specs are matched against existing nodes by sibling key.
- Unkeyed children use their positional index.
- Same key + same kind → the node is updated in place and its `StateSlots`
  survive.
- Same key + different kind → the node and its subtree are replaced; the key
  path still names the slot, but state is fresh.
- Keys missing from the new spec → nodes are dropped and their state is
  released.
- Duplicate named keys are a hard error, not a silent overwrite.

Element identity is a hash of the key path (`ElementId`). This makes identity
independent of pointer addresses and stable across recompositions.

## 4. Boundaries and ownership

| Boundary | Owner | Responsibility |
| --- | --- | --- |
| UI description | `ElementSpec` | Immutable, cheaply cloneable values; no state |
| UI state | `StateSlots` on each live `ElementNode` | Widget-local state with a deterministic lifecycle |
| Application state | `zpui-state::StateStore` | Typed values, subscriptions, batches, declared invalidation impact |
| Reconciliation | `ElementTree` | Diff, preserve/replace nodes, validate keys |
| Layout | `LayoutEngine` | Taffy node lifecycle, constraints, computed `Rect`s |
| Interaction | `zpui-input` + `zpui-runtime` | Typed events, hit scene, three-phase dispatch |
| Focus | `zpui-runtime` | Instance-token ownership, traversal, keyboard routing |
| Frame scheduling | `zpui-runtime::FrameScheduler` | Typed invalidation, bounded event queue, phase ordering |
| Rendering | `zpui-renderer` + `zpui-wgpu` | Ordered draw commands, validation, offscreen wgpu backend |
| Typography | `zpui-text` | Shaping, bidi, font fallback, measurement cache, glyph atlas |
| Text interaction | `zpui-text` | Text positions with affinity, hit testing, caret/selection geometry, navigation primitives over `TextLayout` |

Ownership rules:

- One `Ui` owns one window's tree; there is no global singleton.
- Props are immutable shared values (`Arc<dyn Any + Send + Sync>`); state is
  exclusive and lives on the node.
- Errors are returned, never swallowed. Debug assertions are not error
  handling.
- Public library code contains no `unsafe`; the workspace forbids it.
- Hot paths avoid allocation where practical, but API clarity wins over
  removing every allocation.

## 5. Planned subsystem attachment points

| Subsystem | Planned crate | Attaches at |
| --- | --- | --- |
| Renderer abstraction + first backend | implemented | `FrameScheduler` paint phase → draw provider → `Renderer`; surfaces still deferred |
| Text and typography | implemented | `Ui::set_measure_handler` → measurement; glyph quads → renderer; selection/caret geometry implemented, editing/IME still pending |
| Input and focus | `zpui-input` (implemented core) | Platform adapters translate native events into ZPUI events; clipboard and IME remain |
| Windowing | `zpui-window` | Platform events → `queue_event`; adapter calls `FrameScheduler::run_frame` |
| Accessibility | `zpui-accessibility` | Element tree → semantic tree → AccessKit |
| Widgets | `zpui-widgets` | `ElementSpec` components; widget-local `StateSlots` and shared `StateStore` handles |
| Animation / devtools | `zpui-animation`, `zpui-devtools` | `set_animation_handler`; tree introspection for devtools |

## 6. Known technical risks

- **Layout root sizing:** Taffy treats available space as a soft constraint.
  A root with auto size shrink-wraps its content; callers that want to fill a
  viewport must give the root an explicit size. This will be revisited when
  windowing lands.
- **Whole-tree layout rebuild:** `Ui::sync_layout` currently recreates all
  layout nodes per composition. It is correct and bounded, but not suitable
  for large trees; incremental syncing is a Stage 3/5 task.
- **Identity hashing:** `ElementId` uses FNV-1a. Collisions are possible in
  principle; kind checks reduce the impact but a stronger scheme may be needed
  for very large trees.
- **Text and IME:** shaping, bidi, fallback, rasterization and interaction
  geometry (hit testing, carets, selections, navigation) are provided by
  `zpui-text`; editing, clipboard and IME integration remain future work.
  Interaction approximations (ligature subdivision, 1 px column merging,
  LTR default for empty paragraphs) are documented in ADR-0027.
- **GPU lifecycle:** the offscreen backend has explicit resource lifetimes
  and no per-frame readback, but device-loss recovery and surface handling
  are not implemented.
- **Property allocation:** every spec with props allocates an `Arc`; this is
  acceptable now but must be measured before optimizing.
- **Pointer capture and gestures:** hit testing is geometric only; no capture,
  multi-touch gestures or transformed/rounded hit regions yet.
- **Event handlers:** dispatch is observed by one global callback with the
  current element in `Dispatch`; per-element handler registration is deferred.
- **Frame batching:** composition currently implies layout for every spec,
  including prop-only changes; style-level diffing is future work.
- **Event queue growth:** the event budget bounds work per frame, not queue
  memory; adapters must avoid unbounded event producers.
- **State store threading:** the store is `!Sync`; cross-thread state requires
  a future adapter, not an embedded mutex.
- **Notification limits:** recursive state mutations are drained up to an
  explicit per-flush limit; excess events wait for the next flush.

## 7. Reproduction

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p headless-counter

# GPU-dependent, requires an adapter:
cargo test -p zpui-wgpu --test offscreen -- --ignored
cargo test -p zpui-wgpu --test text -- --ignored
```
