# Status

## Cycle 6 — Stage 6 text, typography and glyph rendering (current)

Cycles 1–5 are summarized in [CHANGELOG.md](CHANGELOG.md); the workspace had
102 passing tests before this cycle began.

### Implemented functionality

- New `zpui-text` crate built on cosmic-text 0.19 with a ZPUI-owned public API:
  `FontDatabase`, `FontId`, `TextStyle`, `TextLayout`, `LineMetrics`,
  `GlyphInstance` and typed `TextError`.
- Unicode segmentation, bidi, complex-script shaping (harfrust), OpenType
  features supported by cosmic-text, fontdb fallback, word wrapping and
  cluster-to-source mapping.
- `TextEngine` exposes `measure_element` for `Ui::set_measure_handler` and
  caches shaped layouts by text/style/available width (256-entry cap).
- Fixed 512×512 RGBA8 glyph atlas with shelf allocation, generation-based
  eviction, inkless-glyph handling and explicit upload state.
- Renderer additions: `Renderer::update_texture` and a tint on
  `TexturedQuad`; the wgpu pipeline now uses alpha blending and renders
  glyph quads from atlas UVs.
- ADRs 0024–0026; MSRV raised to 1.89 for cosmic-text 0.19.

### Supported scripts verified

CPU tests load embedded OFL fonts (Noto Sans, Noto Sans Arabic, Zen Maru
Gothic) and verify:

- Latin and Vietnamese with diacritics and cluster mapping.
- Arabic with RTL run detection and joining-shaped glyphs.
- Japanese kana/kanji via a CJK font.
- Mixed-script text resolving multiple font faces through fallback.
- Word wrapping, baselines, line heights and repeated cached measurements.

Unsupported or unfinished: inline mixed font sizes within one run, variable
font axis control, text selection/caret geometry, IME and subpixel LCD
rendering. Missing glyphs follow cosmic-text/fontdb fallback; ZPUI does not
hide `.notdef` results.

### GPU verification status

Separate ignored GPU tests were executed explicitly on this machine:

```sh
cargo test -p zpui-wgpu --test offscreen -- --ignored   # 3 passed
cargo test -p zpui-wgpu --test text -- --ignored        # 4 passed
```

The text tests read back real pixels and verify glyph ink, multiple lines,
atlas texture updates and scale-dependent raster size. Compilation alone is
not claimed as GPU verification.

### Files changed

- Root: `Cargo.toml`, `ARCHITECTURE.md`, `ROADMAP.md`, `STATUS.md`,
  `CHANGELOG.md`, `README.md`.
- New `crates/zpui-text/`: `Cargo.toml`, `src/{lib,error,style,font,layout,atlas,engine,paint}.rs`,
  `tests/text.rs`, `tests/fonts/*.ttf` and OFL licenses.
- `crates/zpui-renderer/`: texture update method and tinted textured quads.
- `backends/wgpu/`: texture updates, tinted/alpha-blended pipeline, new
  ignored GPU text tests.
- `docs/adr/0024`–`0026`; stage references in ADRs 0005–0007 updated.

### Tests executed and results

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0, no warnings |
| `cargo test --workspace` | exit 0; **117 passed, 0 failed** (GPU tests ignored) |
| `cargo test -p zpui-wgpu --test offscreen -- --ignored` | exit 0; 3 passed |
| `cargo test -p zpui-wgpu --test text -- --ignored` | exit 0; 4 passed |

Local environment caveat unchanged: verification used
`RUSTUP_TOOLCHAIN=1.99.1-x86_64-pc-windows-gnu` because the active MSVC
toolchain cannot link here. CI has not been executed locally. No typography
benchmarks were run; no performance numbers are claimed.

### Known limitations

- Offscreen GPU backend only; no surface presentation or device-loss recovery.
- Text engine is single-threaded and owns its shaping state; no shared cache
  across windows.
- Grayscale glyph masks only; no LCD subpixel rendering.
- Atlas eviction clears all placements, forcing a full re-upload.
- Embedded fonts are test assets under OFL; applications must supply their own
  font bytes or load system fonts.

### Remaining technical debt

- Text selection/cursor geometry, IME and clipboard.
- Inline mixed-size spans and variable-font axes.
- Incremental layout/style diffing; typography benchmarks.
- Window lifecycle and widget layer.

### Next concrete implementation task

Add text selection and cursor geometry (`zpui-text` cluster-based hit testing,
caret rectangles from shaping, and input integration) so a future TextInput
widget can handle editing and IME.
