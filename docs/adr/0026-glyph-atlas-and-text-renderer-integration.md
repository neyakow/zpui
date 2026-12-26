# ADR-0026: Glyph atlas and renderer integration

- Status: Accepted
- Date: 2026-12-25

## Context

Text rendering needs rasterized glyph masks uploaded to a GPU texture,
positioned with glyph offsets and tinted by text color. The existing renderer
already had textured quads but no texture updates or per-quad tint.

## Decision

- `Renderer` gained `update_texture` so a fixed atlas texture can be refreshed
  without recreating the GPU resource.
- `DrawCommand::TexturedQuad` carries a `tint` color; the wgpu pipeline uses
  alpha blending and multiplies sampled texture RGBA by that tint.
- `GlyphAtlas` is a fixed 512×512 RGBA8 surface. Masks are stored as white RGB
  plus alpha. Allocation uses a shelf cursor; when full, all placements are
  evicted, the generation increments and the whole texture is re-uploaded.
- Inkless glyphs (for example spaces) are cached as empty and skipped; they
  are not represented by placeholder glyphs.
- The text crate emits draw commands only; the application/renderer owns the
  atlas texture handle and upload timing.

## Consequences

- Atlas memory is bounded; eviction is coarse but deterministic and testable.
- Colored text does not multiply atlas entries by color, so cache entries stay
  style-independent apart from font, size, weight and raster flags.
- Renderer changes are additive at the trait level but `TexturedQuad` gained a
  field; all in-tree callers were updated.
- Subpixel LCD rendering is intentionally not implemented; grayscale masks
  with a zero subpixel bin keep the cache small and portable.
