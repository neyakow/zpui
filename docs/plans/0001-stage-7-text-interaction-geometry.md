# Implementation plan — Stage 7: text hit testing, caret & selection geometry

- Status: accepted
- Date: 2026-12-26
- Inputs: ADR audit 0001–0026, `zpui-text` source review, cosmic-text 0.19
  source review (`Buffer::hit`, `LayoutRun::cursor_position`, `highlight`,
  `Motion`), probe run against the embedded test fonts.

## Goals

Pure, deterministic, GPU-independent text interaction geometry in
`zpui-text`: a text position model with explicit affinity, coordinate→position
hit testing, position→caret geometry, selection rectangles and keyboard
navigation primitives, integrated with `zpui-input` event vocabulary. No
TextInput widget, no clipboard, no IME in this stage.

## Non-goals (documented as such)

- Editing/ mutation APIs, undo, clipboard, IME composition, platform adapters.
- Per-element event handler registration (still a runtime gap, ADR audit).
- Vertical PageUp/PageDown pixel motion (no viewport in `TextLayout` yet).

## 1. Position model (`crates/zpui-text/src/position.rs`, new)

- `CaretAffinity { Upstream, Downstream }` — associates a caret at an
  ambiguous source boundary with the preceding (Upstream) or following
  (Downstream) grapheme. `Upstream` orders before `Downstream` and maps to
  cosmic-text `Affinity::Before` / `Affinity::After`.
- `TextPosition { byte, affinity }` — UTF-8 byte offset that must lie on a
  grapheme boundary. Validity is a property of the text, so constructors are
  total and layout methods validate/normalize.
- `SelectionDirection { Forward, Backward, Collapsed }` and
  `Selection { anchor, focus }` with `range()` (normalized byte range),
  `is_collapsed()`, `extend_to()` (drag support). Affinities are kept on both
  endpoints for caret rendering.

Unicode facts relied on (verified in probe + tests): one grapheme cluster may
cover many bytes (combining marks, `CR LF`, flag/emoji sequences), one glyph
may cover many graphemes (liga ligatures: `fi`→cluster 0..2, `ffl`→7..10), one
cluster may be rendered by several glyphs (Arabic isolated forms).

## 2. Layout data enrichment (`layout.rs`, `engine.rs`)

`TextLayout` must become self-describing so geometry never needs external
state:

- `TextLayout.text: String` — the full source text including line endings.
- `TextLayout.wrap_width: Option<f32>` — width constraint used while shaping.
- `LineMetrics.top: f32` — y of the row top (removes "cumulative heights"
  assumptions). `LineMetrics.x_origin: f32` — visual left edge of the row in
  glyph space (rows are not always flush-left: an RTL paragraph shaped with a
  fixed width is placed flush-right; probe confirmed x ∈ [W−w, W]).
- `LineMetrics.text` becomes the **visible slice** of the row (it currently
  repeats the whole paragraph for every wrapped row — verified in probe).
- `GlyphInstance.row: usize` — visual row index (distinct from `line`, the
  paragraph index; wrapped rows share one paragraph).
- `GlyphInstance.cluster_start/end` become **absolute source byte offsets**
  (cosmic reports paragraph-local offsets; single-paragraph layouts are
  unchanged).
- `engine::shape` maps clusters through paragraph start offsets, computes row
  slices, `top`, `x_origin` (min glyph x; empty rows use `wrap_width` for RTL
  right-edge anchoring) and `row`. The existing `(line_i, line_top)` dedupe is
  provably dead (line tops strictly increase) and is removed.

No shaping logic is duplicated: geometry consumes the cached `TextLayout`.

## 3. Geometry (`crates/zpui-text/src/geometry.rs`, new)

All functions are pure over `&TextLayout` and deterministic.

- `ParagraphSpan { content, ending }`, `TextLayout::paragraphs()` — source
  ranges per paragraph, mirroring cosmic `LineIter` endings (`\n`, `\r\n`,
  `\r`, `\n\r`; `\r\n`/`\n\r` are single graphemes, so no valid position ever
  falls inside an ending).
- `TextLayout::hit_test(point) -> TextPosition` — mirrors cosmic `Buffer::hit`
  with our row model: row selection by y (clamped above/below), glyph search
  by x with even grapheme subdivision inside multi-glyph clusters, beyond-edge
  handling per paragraph direction (right of an RTL row = logical start, left
  = logical end), empty rows anchor at the paragraph start with Downstream
  affinity. Bytes not covered by any glyph (verified: the space consumed at a
  soft wrap) resolve to the nearest covering row via affinity.
- `CaretGeometry { row, x, top, height, baseline }`, `TextLayout::caret(pos)`
  — resolves the two ambiguous boundary classes explicitly: paragraph/wrap
  boundaries (Upstream → previous row end edge, Downstream → next row start
  edge, so the same byte renders on different rows) and bidi run boundaries
  (Upstream/Downstream can have different x). x comes from shaped glyph edges
  and cluster subdivision — never from summed character widths.
- `TextLayout::selection_rects(selection) -> Vec<Rect>` — per-row merged
  x-spans of selected graphemes (cosmic `highlight` algorithm), so one logical
  selection yields multiple visual rects under bidi; empty rows inside a
  range produce full-width bars; ranges are validated, invalid → empty.
- `TextLayout::snap_to_grapheme(byte)` — clamps onto grapheme boundaries.
- `TextLayout::apply_motion(motion, position)` — navigation primitives:
  grapheme/word previous-next (logical), visual left/right (x-adjacency over
  all caret states of the row — correct for mixed-direction rows, unlike
  paragraph-direction-only motion), visual up/down (column-preserving),
  visual row start/end, document start/end. All return normalized, valid
  positions and `None` when a motion cannot move.

## 4. Input integration (`crates/zpui-text/src/input.rs`, new)

- `zpui-text` gains a `zpui-input` dependency (it depends only on
  `zpui-core`; no cycle, wgpu stays isolated).
- `TextMotion::from_key(key, modifiers)` maps `NamedKey` arrows/Home/End to
  motions (Ctrl→word motion); unsupported keys → `None`.
- `TextLayout::position_for_pointer(event, origin)` maps pointer events to
  text positions.
- Focus-aware interaction stays composition-level: per ADR-0012 the runtime
  routes `KeyDown`/`TextInput` to the focused element and pointer press
  requests focus; the geometry primitives are pure inputs a future TextInput
  widget applies only while focused. No widget is built here.

## 5. Tests

- New integration test `crates/zpui-text/tests/interaction.rs` using the
  embedded OFL fonts and real shaping (no width mocks): UTF-8 boundaries,
  grapheme boundaries, combining marks, ligatures, RTL hit testing, mixed
  direction, CJK, multiline selection, wrapped lines, empty text, caret
  affinity, out-of-bounds clamping, deterministic repeated hit tests,
  hit↔caret round trips, key/pointer integration.
- Unit tests in `position.rs` (ordering, ranges) and `geometry.rs`/
  `input.rs` for text-free edge cases.

## 6. Docs & ADRs

- ADR-0027 (position model, affinity semantics, absolute clusters, row model).
- Update `ARCHITECTURE.md` (topology, boundary table, risks), `ROADMAP.md`
  (Stage 6 selection/caret checkbox), `STATUS.md` (Cycle 7), `CHANGELOG.md`.

## 7. Verification

`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`; keep `unsafe_code = "forbid"`.

## Known limitations to document

- Ligature-internal and multi-glyph-cluster positions use even grapheme
  subdivision inside the cluster (same approximation cosmic-text makes).
- Uncovered bytes at soft-wrap boundaries resolve to the nearest covering row.
- Empty RTL rows anchor at the wrap-width right edge only when a wrap width
  is known.
- No support for inline mixed font sizes, ellipsis, justification or
  transformed text in interaction geometry (not produced by the engine).
- Word motion uses UAX #29 word boundaries of the paragraph text.
