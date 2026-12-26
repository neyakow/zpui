# ADR-0027: Text position model and interaction geometry

- Status: Accepted; implemented in Stage 7
- Date: 2026-12-26

## Context

Stage 6 produced shaped layouts with cluster mapping but no way to turn
coordinates into positions, positions into carets, or ranges into selection
rectangles. A future TextInput widget needs those primitives before editing,
clipboard and IME can land. Interaction geometry must be deterministic,
GPU-independent and correct for UTF-8, graphemes, ligatures, combining
marks, bidirectional text, CJK, wrapping and empty content — without
assuming byte offsets, scalar indices, grapheme indices and glyph indices
are interchangeable, and without summing character widths.

## Decision

- **Position model.** A `TextPosition` is a UTF-8 byte offset that must lie
  on a grapheme boundary, plus an explicit `CaretAffinity`
  (`Upstream` / `Downstream`, matching cosmic-text's `Before` / `After`).
  Validity is a property of the text, so layout methods validate and
  normalize; `Selection` pairs an immutable anchor with a movable focus and
  derives direction and normalized byte range.
- **Self-describing layouts.** `TextLayout` now carries its full source
  text, the wrap width, per-row `top`, `x_origin`, `paragraph` index and the
  row's visible source slice; `GlyphInstance` carries the visual `row` and
  **absolute** source cluster ranges (cosmic reports paragraph-local
  offsets). Interaction geometry is pure over `&TextLayout`: no engine,
  font system or GPU state, no duplicate shaping.
- **Hit testing** mirrors cosmic's algorithm on our row model: row lookup by
  y (clamped above/below), glyph lookup by x with even grapheme subdivision
  inside multi-glyph clusters, beyond-edge resolution per paragraph
  direction (right of an RTL row is its logical start), empty rows anchored
  at their paragraph start. Bytes not covered by any glyph (whitespace a
  soft wrap consumed) resolve to the nearest covering row via affinity.
- **Caret geometry** resolves the two ambiguity classes explicitly:
  paragraph/soft-wrap boundaries (the same byte renders on the previous
  row's end edge with `Upstream` and the next row's start edge with
  `Downstream`) and bidi run boundaries (the affinities render on opposite
  sides of a visual gap). x comes from shaped glyph edges and cluster
  subdivision, never from summed character widths.
- **Selection rectangles** merge selected grapheme spans per row (cosmic's
  `highlight` algorithm), so one logical selection yields several visual
  rectangles under bidi; empty lines inside a range produce a full-width
  bar; a selected line ending extends its row's rectangle to the line box.
- **Navigation** is exposed as `TextMotion` + `apply_motion`: logical
  grapheme/word motions (UAX #29 words, paragraph-local) and visual
  motions. Visual left/right move between rendered caret columns ordered by
  x, which is correct inside mixed-direction rows where
  paragraph-direction-only motion (cosmic's approach) is not. Visual
  up/down preserve the visual column; Home/End are visual row edges.
  Columns within 1 logical px are one column: kerned glyph pairs overlap by
  sub-pixel amounts and must not produce navigation steps.
- **Input integration.** `zpui-text` depends on `zpui-input` (which depends
  only on `zpui-core`): `TextMotion::from_key` maps arrows/Home/End
  (Ctrl/meta → word motions) and `position_for_pointer` maps pointer
  events. Focus awareness stays composition-level: the runtime routes
  keyboard events to the focused element (ADR-0012) and pointer presses
  request focus; a future TextInput widget holds a `Selection` and applies
  these primitives while focused. No widget is built in this stage.

## Consequences

- Interaction geometry is CPU-testable with real shaping (embedded OFL
  fonts) and fully deterministic; repeated hit tests and selections are
  byte-identical.
- `LineMetrics.text` changed meaning (visible slice instead of the whole
  paragraph repeated per wrapped row) and cluster ranges became absolute;
  single-paragraph behavior is unchanged.
- Documented approximations: positions inside ligature clusters subdivide
  the glyph span evenly among graphemes (cosmic's own approximation);
  sub-pixel advances at very small font sizes are not visited by visual
  motion; empty paragraphs resolve to LTR under Unicode's default
  paragraph direction (explicit base direction is unsupported); word
  motions are logical, not visual.
- Not supported yet: editing/mutation, clipboard, IME, PageUp/PageDown
  (no viewport in `TextLayout`), inline mixed font sizes, ellipsis and
  justification in interaction geometry (the engine does not produce them).
