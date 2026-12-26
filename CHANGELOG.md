# Changelog

All notable changes to ZPUI are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
prerelease semantic versions.

## [0.1.0-alpha.7] - Stage 7 text hit testing, caret & selection geometry

### Added

- Text position model in `zpui-text`: `TextPosition` (UTF-8 byte offset at a
  grapheme boundary with explicit `CaretAffinity`), `Selection` with anchor,
  focus, direction and normalized ranges.
- Deterministic interaction geometry over `TextLayout`: `hit_test` (single-
  and multi-line, wrapped, RTL, mixed-direction, ligatures, combining
  marks, CJK, empty lines, out-of-bounds clamping), `caret` geometry with
  explicit paragraph/wrap and bidi-run affinity behavior,
  `selection_rects` (multiple visual rectangles per logical selection),
  `apply_motion` navigation primitives (grapheme/word/visual/row/document)
  and `snap_to_grapheme`.
- Input integration: `TextMotion::from_key` maps arrow/Home/End keys
  (Ctrl/meta → word motions); `TextLayout::position_for_pointer` maps
  pointer events; `zpui-text` now depends on `zpui-input`.
- ADR-0027 and an implementation plan document.

### Changed

- `TextLayout` now stores its source text, wrap width and per-row top,
  x origin and paragraph index; `GlyphInstance` carries the visual row and
  absolute source cluster ranges (previously paragraph-local).
- `LineMetrics.text` is the row's visible source slice (previously the
  whole paragraph was repeated for every wrapped row).

## [0.1.0-alpha.6] - Stage 6 text, typography and glyph rendering

### Added

- `zpui-text` with cosmic-text shaping, bidi, font fallback, measurement
  caching, cluster mapping, line metrics and bounded glyph atlas.
- Typed public font/text/layout API independent of wgpu and windowing.
- `Renderer::update_texture` and tinted, alpha-blended textured quads.
- CPU tests with embedded OFL fonts for Latin, Vietnamese, Arabic, Japanese,
  fallback, wrapping and cache behavior; GPU pixel tests for glyph rendering.
- ADRs 0024–0026.

### Changed

- Workspace MSRV raised to 1.89 (cosmic-text 0.19).
- Roadmap stages renumbered: windowing/widgets moved to Stage 7.

## [0.1.0-alpha.5] — Stage 5 renderer & first wgpu backend

### Added

- `zpui-renderer` and real wgpu 26 offscreen backend with solid rectangles,
  borders, textured quads, scissor clipping and resource lifecycle.
- Paint-phase renderer bridge in `FrameScheduler`; ADRs 0020–0023.

## [0.1.0-alpha.4] — Stage 4 reactive application state

### Added

- `zpui-state` typed store, subscriptions, batching, coalescing and scheduler
  integration; ADRs 0016–0019.

## [0.1.0-alpha.3] — Stage 3 frame scheduler & invalidation

### Added

- Deterministic frame lifecycle, typed invalidation flags and bounded event
  processing; ADRs 0013–0015.

## [0.1.0-alpha.2] — Stage 2 event & input infrastructure

### Added

- Typed events, hit testing, three-phase dispatch, focus management and
  ADRs 0009–0012.

## [0.1.0-alpha.1] — Stage 1 foundation

### Added

- Workspace, core types, Taffy layout, element reconciliation, headless `Ui`,
  example, architecture, roadmap and ADRs 0001–0008.
