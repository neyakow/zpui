# Status

## Cycle 5 — Stage 5 renderer abstraction & first wgpu backend (current)

Cycles 1–4 are summarized in [CHANGELOG.md](CHANGELOG.md); the workspace had
86 passing tests before this cycle began.

### Implemented functionality

- New `zpui-renderer` crate: ordered `DrawList` with solid rectangles,
  borders, textured quads and push/pop clips; explicit validation; logical to
  physical pixel conversion with device scale factor and top-left origin;
  backend-neutral `Renderer` trait and `RenderError`.
- New `backends/wgpu` crate (`zpui-wgpu`): real wgpu 26 offscreen renderer with
  two WGSL pipelines, reusable vertex buffers, scissor clipping, RGBA8 texture
  and buffer resource lifecycle, target resize and explicit pixel readback.
- `FrameScheduler` paint integration: renderer and draw-list provider are
  invoked only for `NEEDS_PAINT`; resize/scale changes reconfigure the target;
  errors become `UiError::Render`; `FrameResult.rendered` reports actual GPU
  submissions. Headless `run_frame` behavior is unchanged without a renderer.
- ADRs 0020–0023 and updated architecture/roadmap documentation.

### GPU verification status

GPU tests live separately in `backends/wgpu/tests/offscreen.rs` and are marked
`#[ignore = "requires a real GPU adapter"]`. They were explicitly executed on
this machine:

```sh
cargo test -p zpui-wgpu --test offscreen -- --ignored
# test result: ok. 3 passed; 0 failed
```

Verified by reading actual pixels from an offscreen texture: solid fill under
scissor clipping, blue fill outside the clip, textured quad sampling, target
resize, resource lifecycle and error reporting. Compilation alone is not
being claimed as GPU verification.

### Architectural changes

```
FrameScheduler paint phase ─► DrawList provider ─► Renderer trait
                                                    │
                                      zpui-wgpu offscreen target
```

`zpui-renderer` depends only on core; `zpui-wgpu` depends on the renderer
interface; runtime depends on renderer but never on wgpu. No global GPU state
exists.

### Files changed

- Root: `Cargo.toml`, `ARCHITECTURE.md`, `ROADMAP.md`, `STATUS.md`,
  `CHANGELOG.md`, `README.md`.
- New `crates/zpui-renderer/`: `Cargo.toml`, `src/{lib,error,geometry,command,renderer}.rs`.
- New `backends/wgpu/`: `Cargo.toml`, `src/{lib,offscreen,encode,pipelines,shaders}.rs`,
  `tests/offscreen.rs`.
- `crates/zpui-runtime/`: `Cargo.toml`, `src/{lib,frame}.rs`, new
  `tests/render_integration.rs`.
- `docs/adr/0020`–`0023`; stage references in ADRs 0004–0007 updated.

### Tests executed and results

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0, no warnings |
| `cargo test --workspace` | exit 0; **102 passed, 0 failed** (GPU tests ignored by default) |
| `cargo test -p zpui-wgpu --test offscreen -- --ignored` | exit 0; **3 passed, 0 failed**, pixel assertions verified |

New CPU coverage includes draw-list validation/order, coordinate conversion,
clipping/batching, renderer frame lifecycle, resize, paint-only/no-op behavior,
error propagation and state-driven paint.

Local environment caveat unchanged: verification used
`RUSTUP_TOOLCHAIN=1.99.1-x86_64-pc-windows-gnu` because the active MSVC
toolchain cannot link here. CI has not been executed locally.

### Known limitations

- Offscreen only: no window surface, presentation or swapchain handling.
- No device-loss recovery; losing the device requires renderer recreation.
- No text, vector paths, transforms or alpha compositing beyond fixed blending.
- No GPU profiling hooks or benchmark numbers.
- GPU tests are ignored by default so CPU-only CI does not require an adapter.
- The draw provider is a callback; there is no widget-to-draw-list layer yet.

### Remaining technical debt

- Window surface adapter and device-loss lifecycle.
- Text/glyph pipeline integration via the renderer.
- Rendering benchmarks and profiling hooks.
- Incremental layout/style diffing and per-element event handlers.

### Next concrete implementation task

Add the text subsystem (`zpui-text`) with shaping, font fallback and glyph
atlas integration through the existing measure handler and textured quads, so
real UI strings can be painted by the renderer.
