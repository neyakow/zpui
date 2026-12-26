//! Shaped text layout results.

use zpui_core::geometry::Size;

use crate::font::FontId;

/// One positioned glyph, with source-text cluster mapping.
///
/// Cluster byte ranges are **absolute offsets into the source text** shaped
/// for this layout, including offsets of any preceding paragraphs. One glyph
/// may cover a multi-byte grapheme cluster (ligatures, combining marks) and
/// one cluster may be rendered by several glyphs; cluster ranges, not glyph
/// counts, are the source mapping.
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
    /// Logical glyph advance width.
    pub width: f32,
    /// Logical glyph height.
    pub height: f32,
    /// First byte of the source cluster.
    pub cluster_start: usize,
    /// One past the last byte of the source cluster.
    pub cluster_end: usize,
    /// Index of the source paragraph containing this glyph.
    pub line: usize,
    /// Index of the visual row containing this glyph.
    ///
    /// Wrapped paragraphs span several visual rows that share one `line`.
    pub row: usize,
    /// Unicode bidi embedding level; even is left-to-right.
    pub bidi_level: u8,
}

/// Metrics for one visual row of laid-out text.
///
/// Rows are stacked top to bottom; `top` is the y of the row's top edge in
/// layout coordinates and `x_origin` the visual left edge in glyph space.
/// Right-to-left paragraphs shaped with a width constraint are placed flush
/// right, so `x_origin` is not always zero.
#[derive(Debug, Clone, PartialEq)]
pub struct LineMetrics {
    /// Visible source text of this row (excluding line endings).
    pub text: String,
    /// y of the row's top edge within the layout.
    pub top: f32,
    /// Visual left edge of the row within the layout.
    pub x_origin: f32,
    /// Logical line width.
    pub width: f32,
    /// Distance from the line top to its baseline.
    pub baseline: f32,
    /// Distance from one line top to the next.
    pub height: f32,
    /// Index of the source paragraph this row belongs to.
    pub paragraph: usize,
    /// Line is right-to-left.
    pub rtl: bool,
}

/// Complete result of shaping and laying out one string.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLayout {
    /// The full source text this layout was shaped from, including line
    /// endings. Interaction geometry validates positions against it.
    pub text: String,
    /// Width constraint used while shaping, if any.
    pub wrap_width: Option<f32>,
    /// Intrinsic logical size of the text.
    pub size: Size,
    /// Visual rows in top-to-bottom order.
    pub lines: Vec<LineMetrics>,
    /// All glyphs in visual order, grouped by visual row.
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
            text: String::new(),
            wrap_width: None,
            size: Size::ZERO,
            lines: Vec::new(),
            glyphs: Vec::new(),
        };
        assert_eq!(layout.line_count(), 0);
        assert_eq!(layout.baseline(0), None);
        assert!(layout.glyphs_for_byte(0).is_empty());
    }
}
