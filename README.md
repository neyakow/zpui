# ZPUI

A greenfield, Rust-first, GPU-native UI framework for desktop applications,
developer tools and other demanding graphical software. ZPUI is independent of
GPUI: its composition model, runtime, renderer abstraction and widget layer are
designed from scratch.

**Current status: headless runtime with text and GPU rendering (Stage 6).**
Composition, layout, typed events, focus, frame scheduling, state store,
Unicode text shaping and a real wgpu 26 offscreen renderer work and are
tested. There is no window surface, text selection/IME or timer policy yet.
See [STATUS.md](STATUS.md) for verified results and [ROADMAP.md](ROADMAP.md)
for what comes next.

## Workspace

| Crate | Purpose |
| --- | --- |
| `zpui-core` | Geometry, color, identity, invalidation and layout style vocabulary |
| `zpui-layout` | Taffy-backed, GPU-independent layout engine |
| `zpui-input` | Platform-neutral events, phases and pure hit testing |
| `zpui-element` | Element specs, retained tree, keyed reconciliation, per-element state |
| `zpui-state` | Typed stores, subscriptions, batching and change notifications |
| `zpui-text` | Text shaping, font fallback, measurement and glyph atlas |
| `zpui-renderer` | Backend-neutral draw commands, viewport semantics and renderer trait |
| `zpui-runtime` | Headless `Ui`: composition, scheduling and layout |
| `backends/wgpu` (`zpui-wgpu`) | Real wgpu 26 offscreen renderer |
| `headless-counter` | Runnable example (example crate) |

Text, window, accessibility, widget, animation and devtools crates are
intentionally not created until their subsystems are implemented.

## Example

```rust
use zpui_core::geometry::Size;
use zpui_runtime::prelude::*;
use zpui_runtime::Ui;
use zpui_state::StateStore;

struct Window;

let spec = ElementSpec::new::<Window>()
    .with_style(LayoutStyle::fixed(200.0, 40.0));
let mut ui = Ui::new(spec, Size::new(200.0, 40.0)).unwrap();
println!("{:?}", ui.root_rect());

// Synthetic input works without any window or platform backend.
ui.set_event_handler(|event, _| println!("{:?}", event.event));
ui.submit_event(Event::pointer_moved(Point::new(10.0, 10.0)))
    .unwrap();

// State changes feed invalidation; frames run on demand.
let mut store = StateStore::new();
let accent = store.create_tracked(0u32, Invalidation::NEEDS_PAINT);
store.set(accent, 1);
let mut scheduler = FrameScheduler::new();
let frame = scheduler.run_frame_with_state(&mut ui, &mut store).unwrap();
assert!(frame.painted);
```

Run the complete example:

```sh
cargo run -p headless-counter
```

## Development

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Requires a GPU adapter; verifies rendered pixels via readback.
cargo test -p zpui-wgpu --test offscreen -- --ignored
cargo test -p zpui-wgpu --test text -- --ignored
```

Architecture and long-term decisions live in
[ARCHITECTURE.md](ARCHITECTURE.md) and [docs/adr/](docs/adr/).

## License

Apache-2.0. See [LICENSE](LICENSE).
