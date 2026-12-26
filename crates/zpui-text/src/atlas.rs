//! Bounded RGBA8 glyph atlas with generation-based eviction.

use std::collections::HashMap;

use zpui_renderer::UvRect;

use crate::error::TextError;

const INITIAL_SIZE: u32 = 512;
const MAX_SIZE: u32 = 512;

/// Key identifying one rasterized glyph variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct AtlasKey {
    pub(crate) font: u64,
    pub(crate) glyph: u16,
    pub(crate) size_bits: u32,
    pub(crate) x_bin: u8,
    pub(crate) y_bin: u8,
    pub(crate) flags: u32,
}

/// Location of a glyph inside the atlas texture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtlasPlacement {
    /// Pixel x in the atlas.
    pub x: u32,
    /// Pixel y in the atlas.
    pub y: u32,
    /// Rasterized width.
    pub width: u32,
    /// Rasterized height.
    pub height: u32,
    /// Normalized texture coordinates.
    pub uv: UvRect,
    /// X offset from the glyph origin to the image origin.
    pub offset_x: i32,
    /// Y offset from the glyph origin to the image origin.
    pub offset_y: i32,
    /// Atlas generation this placement belongs to.
    pub generation: u64,
}

/// CPU-side glyph atlas texture.
///
/// The texture is RGBA8: mask alpha is stored in the alpha channel and RGB is
/// white so a draw command tint can color glyphs without re-rasterizing.
#[derive(Debug)]
pub struct GlyphAtlas {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
    cursor_x: u32,
    cursor_y: u32,
    row_height: u32,
    generation: u64,
    dirty: bool,
    placements: HashMap<AtlasKey, AtlasPlacement>,
}

impl Default for GlyphAtlas {
    fn default() -> Self {
        Self::new()
    }
}

impl GlyphAtlas {
    /// Creates an empty 256×256 atlas.
    pub fn new() -> Self {
        Self {
            pixels: vec![0; (INITIAL_SIZE * INITIAL_SIZE * 4) as usize],
            width: INITIAL_SIZE,
            height: INITIAL_SIZE,
            cursor_x: 0,
            cursor_y: 0,
            row_height: 0,
            generation: 1,
            dirty: true,
            placements: HashMap::new(),
        }
    }

    /// Returns current atlas dimensions.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Returns the RGBA8 pixels.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Returns the current generation.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Returns true when a renderer should upload the texture again.
    pub fn needs_upload(&self) -> bool {
        self.dirty
    }

    /// Marks the current pixels as uploaded.
    pub fn mark_uploaded(&mut self) {
        self.dirty = false;
    }

    /// Returns a cached placement, if the glyph is resident.
    pub(crate) fn get(&self, key: &AtlasKey) -> Option<&AtlasPlacement> {
        self.placements.get(key)
    }

    /// Returns the number of resident glyphs.
    pub fn len(&self) -> usize {
        self.placements.len()
    }

    /// Returns whether the atlas has no glyphs.
    pub fn is_empty(&self) -> bool {
        self.placements.is_empty()
    }

    /// Adds a rasterized glyph to the atlas.
    pub(crate) fn insert(
        &mut self,
        key: AtlasKey,
        width: u32,
        height: u32,
        alpha: &[u8],
        offset_x: i32,
        offset_y: i32,
    ) -> Result<AtlasPlacement, TextError> {
        if width == 0 || height == 0 {
            return Err(TextError::Rasterize("empty glyph image".into()));
        }
        if alpha.len() < (width * height) as usize {
            return Err(TextError::Rasterize("glyph image is too small".into()));
        }
        self.reserve(width, height)?;
        let x = self.cursor_x;
        let y = self.cursor_y;
        for row in 0..height {
            for column in 0..width {
                let alpha_value = alpha[(row * width + column) as usize];
                let index = (((y + row) * self.width + x + column) * 4) as usize;
                self.pixels[index] = 255;
                self.pixels[index + 1] = 255;
                self.pixels[index + 2] = 255;
                self.pixels[index + 3] = alpha_value;
            }
        }
        self.cursor_x += width;
        self.row_height = self.row_height.max(height);
        self.dirty = true;
        let placement = AtlasPlacement {
            x,
            y,
            width,
            height,
            uv: UvRect::new(
                x as f32 / self.width as f32,
                y as f32 / self.height as f32,
                (x + width) as f32 / self.width as f32,
                (y + height) as f32 / self.height as f32,
            ),
            offset_x,
            offset_y,
            generation: self.generation,
        };
        self.placements.insert(key, placement);
        Ok(placement)
    }

    fn reserve(&mut self, width: u32, height: u32) -> Result<(), TextError> {
        if width > MAX_SIZE || height > MAX_SIZE || width > self.width || height > self.height {
            return Err(TextError::AtlasFull);
        }
        if self.cursor_x + width > self.width || self.cursor_y + height > self.height {
            self.evict_all();
        }
        if self.cursor_x + width > self.width {
            self.cursor_x = 0;
            self.cursor_y += self.row_height;
            self.row_height = 0;
        }
        if self.cursor_y + height > self.height {
            self.evict_all();
        }
        Ok(())
    }

    fn evict_all(&mut self) {
        self.placements.clear();
        self.pixels.fill(0);
        self.cursor_x = 0;
        self.cursor_y = 0;
        self.row_height = 0;
        self.generation += 1;
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u16) -> AtlasKey {
        AtlasKey {
            font: 1,
            glyph: n,
            size_bits: 16.0_f32.to_bits(),
            x_bin: 0,
            y_bin: 0,
            flags: 0,
        }
    }

    #[test]
    fn inserts_glyphs_and_reports_upload() {
        let mut atlas = GlyphAtlas::new();
        assert!(atlas.needs_upload());
        let placement = atlas.insert(key(1), 2, 2, &[255; 4], 0, 0).unwrap();
        assert_eq!(placement.x, 0);
        assert_eq!(placement.y, 0);
        assert_eq!(placement.uv.max_x, 2.0 / 512.0);
        atlas.mark_uploaded();
        assert!(!atlas.needs_upload());
        assert!(atlas.get(&key(1)).is_some());
    }

    #[test]
    fn eviction_increments_generation_and_reuses_space() {
        let mut atlas = GlyphAtlas::new();
        let generation = atlas.generation();
        for index in 0..5000u16 {
            atlas.insert(key(index), 8, 8, &[255u8; 64], 0, 0).unwrap();
        }
        assert!(!atlas.is_empty());
        let placement = atlas.insert(key(6000), 8, 8, &[255u8; 64], 0, 0).unwrap();
        assert!(atlas.generation() > generation);
        assert_eq!(placement.generation, atlas.generation());
        assert!(atlas.needs_upload());
    }

    #[test]
    fn oversized_glyph_is_rejected() {
        let mut atlas = GlyphAtlas::new();
        assert!(matches!(
            atlas.insert(key(1), 2048, 8, &[0u8; 16_384], 0, 0),
            Err(TextError::AtlasFull)
        ));
    }
}
