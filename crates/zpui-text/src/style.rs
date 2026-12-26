//! Font and paragraph style descriptors.

use zpui_core::color::Color;

/// Font family request, ordered by preference.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FontFamily {
    /// A specific family name.
    Name(String),
    /// Sans-serif generic family.
    SansSerif,
    /// Serif generic family.
    Serif,
    /// Monospace generic family.
    Monospace,
}

impl FontFamily {
    /// Creates a named family.
    pub fn named(name: impl Into<String>) -> Self {
        Self::Name(name.into())
    }
}

/// Text alignment within a measured width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAlign {
    /// Start of the line according to paragraph direction.
    Start,
    /// Center of the line.
    Center,
    /// End of the line according to paragraph direction.
    End,
}

/// Style used for shaping, measurement and painting.
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    /// Ordered family preference list; fallback is applied automatically.
    pub families: Vec<FontFamily>,
    /// Font size in logical pixels.
    pub size: f32,
    /// Font weight on the CSS-like 100–900 scale.
    pub weight: u16,
    /// Line height in logical pixels.
    pub line_height: f32,
    /// Text color.
    pub color: Color,
    /// Paragraph alignment.
    pub align: TextAlign,
}

impl TextStyle {
    /// Creates a style with a default 1.2 line height and opaque white text.
    pub fn new(size: f32, families: Vec<FontFamily>) -> Self {
        Self {
            families,
            size,
            weight: 400,
            line_height: size * 1.2,
            color: Color::WHITE,
            align: TextAlign::Start,
        }
    }

    /// Sets the font weight.
    pub fn with_weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    /// Sets the line height.
    pub fn with_line_height(mut self, line_height: f32) -> Self {
        self.line_height = line_height;
        self
    }

    /// Sets the text color.
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Sets paragraph alignment.
    pub fn with_align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Returns whether the style is usable for shaping.
    pub fn is_valid(&self) -> bool {
        self.size.is_finite()
            && self.size > 0.0
            && self.line_height.is_finite()
            && self.line_height > 0.0
            && (100..=900).contains(&self.weight)
            && !self.families.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_validation() {
        let style = TextStyle::new(16.0, vec![FontFamily::SansSerif]);
        assert!(style.is_valid());
        assert!(!TextStyle::new(0.0, vec![FontFamily::SansSerif]).is_valid());
        assert!(!TextStyle::new(16.0, vec![]).is_valid());
        assert!(!style.clone().with_weight(50).is_valid());
    }
}
