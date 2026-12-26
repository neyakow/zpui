# ADR-0025: Typography architecture and public text API

- Status: Accepted; implemented in Stage 6
- Date: 2026-12-25

## Context

Unicode segmentation, bidi, complex shaping, OpenType features and font
fallback are mature problems solved by cosmic-text. ZPUI still needs a stable
API that does not expose third-party types, measurement shared with layout,
and deterministic cache behavior.

## Decision

- New `zpui-text` crate depends on `zpui-core`, `zpui-layout`,
  `zpui-renderer`, cosmic-text 0.19 and fontdb 0.23. It has no wgpu,
  runtime or windowing dependency.
- Public types (`FontDatabase`, `FontId`, `TextStyle`, `TextLayout`,
  `LineMetrics`, `GlyphInstance`, `TextError`) are ZPUI-owned. Cosmic types
  remain private to the crate.
- `FontDatabase` owns font bytes; `TextEngine` copies the database into a
  cosmic `FontSystem`. There is no global registry.
- `TextEngine::shape` uses `Shaping::Advanced` with `Wrap::WordOrGlyph`.
  Cluster byte ranges come from shaped glyphs, not from Unicode scalars.
- `measure_element` implements the layout measure callback path; measured
  layouts are cached by text, style and available width, capped at 256
  entries, and invalidated on scale changes.
- Element bindings connect a stable `ElementId` to text/style so measurement
  and rendering use the same shaped result.

## Consequences

- Latin, Vietnamese, Arabic and Japanese were verified with embedded OFL
  fonts; fallback is delegated to fontdb/cosmic and reported through glyph
  font ids.
- One glyph does not necessarily map to one scalar; selection/caret mapping
  must use cluster ranges.
- Inline mixed font sizes inside one text run are not supported; use separate
  layouts/styles. Weights and family fallback are supported.
- Unsupported scripts are not silently substituted by ZPUI code; cosmic's
  fallback and `.notdef` behavior is observable through glyph data.
