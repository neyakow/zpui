# ZPUI

A greenfield, Rust-first, GPU-native UI framework for desktop applications,
developer tools and other demanding graphical software. ZPUI is independent of
GPUI: its composition model, runtime, renderer abstraction and widget layer are
designed from scratch.

**Current status: headless runtime with scheduling (Stage 3).**
Composition, reconciliation, layout, typed event dispatch, hit testing, focus
and a deterministic frame scheduler with explicit invalidation work and are
tested without a window. There is no platform adapter, text shaping, GPU
renderer or timer policy yet. See [STATUS.md](STATUS.md) for verified results
and [ROADMAP.md](ROADMAP.md) for what comes next.

## Workspace

| Crate | Purpose |
| --- | --- |
| `zpui-core` | Geometry, color, identity and layout style vocabulary |
| `zpui-layout` | Taffy-backed, GPU-independent layout engine |
| `zpui-input` | Platform-neutral events, phases and pure hit testing |
| `zpui-element` | Element specs, retained tree, keyed reconciliation, per-element state |
| `zpui-runtime` | Headless `Ui`: composition, scheduling and layout |
| `headless-counter` | Runnable example (example crate) |

Renderer, text, window, accessibility, widget, animation and devtools crates
are intentionally not created until their subsystems are implemented.

## Example

```rust
use zpui_core::geometry::Size;
use zpui_runtime::prelude::*;
use zpui_runtime::Ui;

struct Window;

let spec = ElementSpec::new::<Window>()
    .with_style(LayoutStyle::fixed(200.0, 40.0));
let mut ui = Ui::new(spec, Size::new(200.0, 40.0)).unwrap();
println!("{:?}", ui.root_rect());

// Synthetic input works without any window or platform backend.
ui.set_event_handler(|event, _| println!("{:?}", event.event));
ui.submit_event(Event::pointer_moved(Point::new(10.0, 10.0)))
    .unwrap();

// Demand-driven frames are scheduled separately from UI state.
let mut scheduler = FrameScheduler::new();
scheduler.invalidate(Invalidation::NEEDS_PAINT);
let frame = scheduler.run_frame(&mut ui).unwrap();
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
```

Architecture and long-term decisions live in
[ARCHITECTURE.md](ARCHITECTURE.md) and [docs/adr/](docs/adr/).

## License

Apache-2.0. See [LICENSE](LICENSE).
