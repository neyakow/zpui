# ZPUI

A greenfield, Rust-first, GPU-native UI framework for desktop applications,
developer tools and other demanding graphical software. ZPUI is independent of
GPUI: its composition model, runtime, renderer abstraction and widget layer are
designed from scratch.

**Current status: early foundation (Stage 1).** The headless composition →
reconciliation → layout pipeline works and is tested. There is no window,
event loop, text shaping or GPU renderer yet. See [STATUS.md](STATUS.md) for
verified results and [ROADMAP.md](ROADMAP.md) for what comes next.

## Workspace

| Crate | Purpose |
| --- | --- |
| `zpui-core` | Geometry, color, identity and layout style vocabulary |
| `zpui-layout` | Taffy-backed, GPU-independent layout engine |
| `zpui-element` | Element specs, retained tree, keyed reconciliation, per-element state |
| `zpui-runtime` | Headless `Ui`: composition, scheduling and layout |
| `headless-counter` | Runnable example (example crate) |

Renderer, text, input, window, accessibility, widget, animation and devtools
crates are intentionally not created until their subsystems are implemented.

## Example

```rust
use zpui_core::geometry::Size;
use zpui_runtime::prelude::*;
use zpui_runtime::Ui;

struct Window;

let spec = ElementSpec::new::<Window>()
    .with_style(LayoutStyle::fixed(200.0, 40.0));
let ui = Ui::new(spec, Size::new(200.0, 40.0)).unwrap();
println!("{:?}", ui.root_rect());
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
