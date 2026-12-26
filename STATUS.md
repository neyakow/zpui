# Status

## Cycle 7 — Stage 7 text hit testing, caret & selection geometry (current)

Cycles 1–6 are summarized in [CHANGELOG.md](CHANGELOG.md); the workspace had
117 passing tests before this cycle began.

### Implemented functionality

- Text position model in `zpui-text`: `TextPosition` (UTF-8 byte offset on a
  grapheme boundary with explicit `CaretAffinity::Upstream/Downstream`),
  `Selection` (anchor, focus, direction, normalized byte range,
  `extend_to` for drag), `SelectionDirection`.
- `TextLayout` is self-describing: source text, wrap width, per-row `top`,
  `x_origin`, `paragraph` and visible source slice; `GlyphInstance` carries
  the visual row and absolute source cluster ranges.
- Pure, deterministic geometry over shaped layouts (no engine or GPU state,
  no duplicate shaping):
  - `hit_test`: single-line, multiline, wrapped, RTL, mixed-direction,
    ligatures, combining marks, CJK, empty lines; positions outside bounds
    clamp deterministically; bytes uncovered by a soft wrap resolve to the
    nearest covering row.
  - `caret`: caret geometry from shaped glyph edges and cluster subdivision
    (never summed character widths); explicit affinity behavior at
    paragraph/soft-wrap boundaries (same byte, different row) and at bidi
    run boundaries (same byte, opposite sides of a visual gap).
  - `selection_rects`: one logical selection produces one rectangle per
    touched row and several per row under bidi; empty lines inside a range
    produce full-width bars; selected line endings extend their row's
    rectangle to the line box.
  - `apply_motion` navigation primitives: grapheme and word (UAX #29)
    motions in logical order; visual left/right by rendered column (correct
    for mixed-direction rows); visual up/down preserving the column;
    visual row start/end; document start/end.
  - `snap_to_grapheme` and `paragraphs()` source-range exposure.
- Input integration: `TextMotion::from_key` maps arrows/Home/End (with
  Ctrl/meta to word motions); `TextLayout::position_for_pointer` maps
  pointer events relative to an element origin; `zpui-text` depends on
  `zpui-input` (which depends only on `zpui-core`). Per ADR-0012 the
  runtime routes keyboard events to the focused element and pointer press
  requests focus — the primitives are what a future TextInput widget
  applies while focused. No TextInput widget, clipboard or IME was built.

### Verification highlights (all with real shaping, embedded OFL fonts)

- `fi` shapes into one ligature glyph covering bytes 0..2; the interior
  grapheme boundary renders inside the glyph and round-trips through hit
  testing.
- Arabic hit testing maps beyond-right clicks to the logical start and
  beyond-left to the logical end; visual motion walks rendered columns and
  ends at the logical end.
- In `"abc مرحبا xyz"`, byte 4's two affinities render 42.3 px apart
  at a 20 px font size (the test asserts > 20 px), on opposite sides of
  the Arabic run, and a visual `Right` from the run boundary exits the
  Arabic word.
- A selection covering Latin + the first Arabic character produces two
  disjoint rectangles on one row.
- At a soft wrap, one byte renders on the previous row's end edge
  (Upstream) or the next row's start edge (Downstream).

### Unsupported or unfinished

Text editing/mutation, undo, clipboard and IME; PageUp/PageDown motion (no
viewport in `TextLayout`); explicit base paragraph direction (empty
paragraphs resolve to LTR by Unicode default); inline mixed font sizes,
variable-font axes, ellipsis and justification in interaction geometry.
Documented approximations: even grapheme subdivision inside ligature
clusters, 1 px visual column merging (kerned glyph edges overlap
sub-pixel), logical (not visual) word motions. See ADR-0027.

### Files changed

- `crates/zpui-text/`: new `src/position.rs`, `src/geometry.rs`,
  `src/input.rs`; `layout.rs` and `engine.rs` enriched (absolute clusters,
  row/paragraph metrics, source text, wrap width); `Cargo.toml` gains
  `zpui-input` and `unicode-segmentation`; new `tests/interaction.rs`.
- Root: `Cargo.toml` (workspace dependency), `ARCHITECTURE.md`,
  `ROADMAP.md`, `STATUS.md`, `CHANGELOG.md`.
- `docs/adr/0027`, `docs/plans/0001-stage-7-text-interaction-geometry.md`.

### Tests executed and results

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0, no warnings |
| `cargo test --workspace` | exit 0; **146 passed, 0 failed** (7 GPU tests ignored) |
| `cargo test -p zpui-wgpu --test offscreen -- --ignored` | exit 0; 3 passed |
| `cargo test -p zpui-wgpu --test text -- --ignored` | exit 0; 4 passed |

New tests: 23 in `crates/zpui-text/tests/interaction.rs` plus 6 unit tests in
`position.rs` and `geometry.rs` (117 → 146). Local environment caveat unchanged:
verification used `RUSTUP_TOOLCHAIN=1.99.1-x86_64-pc-windows-gnu` because
the active MSVC toolchain cannot link here. CI has not been executed
locally. No benchmarks were run; no performance numbers are claimed.

### Known limitations

- Unchanged from cycle 6: offscreen-only GPU backend, single-threaded text
  engine, grayscale masks, atlas eviction forces full re-upload.
- Interaction geometry assumes one style per layout and engine-produced
  layouts (no transforms, no per-span styles, no ellipsis/justify).
- Navigation tolerances and ligature subdivision are documented in
  ADR-0027 and pinned by tests.

### Remaining technical debt

- Text editing model (mutation, undo), clipboard and IME boundaries.
- Widget layer (the first consumer of these primitives).
- Incremental layout/style diffing; typography benchmarks.

### Next concrete implementation task

Build the core widget layer (Stage 7 of the roadmap), starting with Label
and a TextInput that composes `Selection` + `apply_motion` +
`position_for_pointer` with runtime focus, then define the clipboard and
IME boundaries it needs.
