//! Shaped text layout results.

use zpui_core::geometry::Size;

use crate::font::FontId;

/// One positioned glyph, with source-text cluster mapping.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphInstance {
    /// Font face selected for this glyph.
    pub font: FontId,
    /// Glyph id inside that font.
    pub glyph: u16,
    /// Logical x position of the glyph image origin.
    pub x: f32,
    /// Logical y position of the glyph image origin.
    pub y: f32,
    /// Logical glyph width.
    pub width: f32,
    /// Logical glyph height.
    pub height: f32,
    /// First byte of the source cluster.
    pub cluster_start: usize,
    /// One past the last byte of the source cluster.
    pub cluster_end: usize,
    /// Index of the line containing this glyph.
    pub line: usize,
    /// Unicode bidi embedding level; even is left-to-right.
    pub bidi_level: u8,
}

/// Metrics for one laid-out line.
#[derive(Debug, Clone, PartialEq)]
pub struct LineMetrics {
    /// Source text of the line.
    pub text: String,
    /// Logical line width.
    pub width: f32,
    /// Distance from the line top to its baseline.
    pub baseline: f32,
    /// Distance from one line top to the next.
    pub height: f32,
    /// Line is right-to-left.
    pub rtl: bool,
}

/// Complete result of shaping and laying out one string.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLayout {
    /// Intrinsic logical size of the text.
    pub size: Size,
    /// Lines in visual order.
    pub lines: Vec<LineMetrics>,
    /// All glyphs in visual order.
    pub glyphs: Vec<GlyphInstance>,
}

impl TextLayout {
    /// Returns the number of visual lines.
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Returns baseline offset for a line, if present.
    pub fn baseline(&self, line: usize) -> Option<f32> {
        self.lines.get(line).map(|metrics| metrics.baseline)
    }

    /// Returns glyphs whose source cluster contains `byte_index`.
    pub fn glyphs_for_byte(&self, byte_index: usize) -> Vec<&GlyphInstance> {
        self.glyphs
            .iter()
            .filter(|glyph| glyph.cluster_start <= byte_index && byte_index < glyph.cluster_end)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_layout_has_no_lines() {
        let layout = TextLayout {
            size: Size::ZERO,
            lines: Vec::new(),
            glyphs: Vec::new(),
        };
        assert_eq!(layout.line_count(), 0);
        assert_eq!(layout.baseline(0), None);
        assert!(layout.glyphs_for_byte(0).is_empty());
    }
}
