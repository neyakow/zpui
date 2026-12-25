# ADR-0005: cosmic-text as the typography foundation

- Status: Accepted; implementation deferred to Stage 4
- Date: 2026-12-25

## Context

Text needs Unicode, shaping, bidirectional layout, font fallback, glyph
caching, variable fonts, high-DPI rendering, selection geometry and IME
support. A custom shaper would be a large, high-risk project with little
architectural benefit.

## Decision

- Evaluate and integrate cosmic-text for shaping, bidi and font fallback.
- Wire text measurement through `Ui::set_measure_handler` so layout remains
  backend-independent.
- Have the renderer own the glyph cache/atlas and rasterized glyph upload.
- Keep selection and cursor geometry in `zpui-text`, derived from the same
  shaped layout used for rendering.
- If cosmic-text proves unable to meet a concrete requirement, record the
  limitation in a new ADR and evaluate swash or fontdue for that specific
  need.

## Consequences

- Text quality does not depend on the quality of ZPUI's own shaper.
- Font discovery and fallback configuration have platform-specific behavior
  that must be isolated and tested.
- No text code exists yet; the measure hook is the only current integration
  point.
