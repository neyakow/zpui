//! Glyph rasterization and draw-command emission.

use cosmic_text::{CacheKey, CacheKeyFlags, SubpixelBin};
use zpui_core::geometry::{Point, Rect, Size};
use zpui_core::id::ElementId;
use zpui_renderer::{DrawList, TextureId};

use crate::atlas::{AtlasKey, AtlasPlacement};
use crate::engine::TextEngine;
use crate::error::TextError;
use crate::layout::{GlyphInstance, TextLayout};
use crate::style::TextStyle;

impl TextEngine {
    /// Rasterizes one glyph into the atlas and returns its placement.
    /// Rasterizes a glyph into the atlas, or returns `None` for inkless glyphs
    /// such as spaces.
    pub fn rasterize_glyph(
        &mut self,
        glyph: &GlyphInstance,
        style: &TextStyle,
    ) -> Result<Option<AtlasPlacement>, TextError> {
        let key = self.atlas_key(glyph, style);
        if let Some(placement) = self.atlas().get(&key) {
            return Ok(Some(*placement));
        }
        if self.empty_glyphs.contains(&key) {
            return Ok(None);
        }
        let cache_key = CacheKey {
            font_id: self.font_db.fontdb_id(glyph.font)?,
            glyph_id: glyph.glyph,
            font_size_bits: (style.size * self.scale).to_bits(),
            x_bin: SubpixelBin::Zero,
            y_bin: SubpixelBin::Zero,
            font_weight: fontdb::Weight(style.weight),
            flags: CacheKeyFlags::empty(),
        };
        let image = self
            .rasterizer
            .get_image_uncached(&mut self.font_system, cache_key)
            .ok_or_else(|| TextError::Rasterize("no image for glyph".into()))?;
        let width = image.placement.width;
        let height = image.placement.height;
        if width == 0 || height == 0 {
            self.empty_glyphs.insert(key);
            return Ok(None);
        }
        let offset_x = image.placement.left;
        let offset_y = -image.placement.top;
        let placement =
            self.atlas_mut()
                .insert(key, width, height, &image.data, offset_x, offset_y)?;
        Ok(Some(placement))
    }

    /// Emits textured quads for a shaped layout.
    ///
    /// `texture` must refer to a renderer texture containing the current
    /// atlas pixels; callers manage its lifecycle with the renderer.
    pub fn append_text(
        &mut self,
        list: &mut DrawList,
        layout: &TextLayout,
        origin: Point,
        style: &TextStyle,
        texture: TextureId,
    ) -> Result<(), TextError> {
        let scale = self.scale;
        for glyph in &layout.glyphs {
            let Some(placement) = self.rasterize_glyph(glyph, style)? else {
                continue;
            };
            let rect = Rect::new(
                Point::new(
                    origin.x + glyph.x + placement.offset_x as f32 / scale,
                    origin.y + glyph.y + placement.offset_y as f32 / scale,
                ),
                Size::new(
                    placement.width as f32 / scale,
                    placement.height as f32 / scale,
                ),
            );
            list.textured_quad_tinted(rect, texture, placement.uv, style.color);
        }
        Ok(())
    }

    /// Emits draw commands for a layout previously bound to an element.
    pub fn append_bound_text(
        &mut self,
        list: &mut DrawList,
        id: ElementId,
        origin: Point,
        texture: TextureId,
    ) -> Result<(), TextError> {
        let (text, style) = self
            .bindings
            .get(&id)
            .cloned()
            .ok_or(TextError::MissingBinding(id))?;
        let layout = self.measure(&text, &style, None)?;
        self.append_text(list, &layout, origin, &style, texture)
    }

    fn atlas_key(&self, glyph: &GlyphInstance, style: &TextStyle) -> AtlasKey {
        AtlasKey {
            font: glyph.font.raw(),
            glyph: glyph.glyph,
            size_bits: (style.size * self.scale).to_bits(),
            x_bin: 0,
            y_bin: 0,
            flags: 0,
        }
    }
}
