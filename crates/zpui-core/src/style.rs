//! Layout style vocabulary.
//!
//! ZPUI uses [Taffy](https://docs.rs/taffy) as its layout algorithm provider
//! (see ADR-0002). This module exposes its style model under ZPUI names and
//! adds a small ergonomic layer. No layout logic lives in this crate.

pub use taffy::AlignItems;
pub use taffy::Dimension;
pub use taffy::Display;
pub use taffy::FlexDirection;
pub use taffy::Position;
pub use taffy::Style as LayoutStyle;
use taffy::prelude::TaffyMaxContent;

/// Maximum-content available space, used for intrinsic sizing.
pub const MAX_CONTENT: taffy::Size<taffy::AvailableSpace> = taffy::Size::MAX_CONTENT;

/// Creates an absolute length dimension.
pub fn length(value: f32) -> Dimension {
    Dimension::length(value)
}

/// Creates a percentage dimension, expressed from 0 to 100.
pub fn percent(value: f32) -> Dimension {
    Dimension::percent(value / 100.0)
}

/// Creates an automatic dimension.
pub fn auto() -> Dimension {
    Dimension::auto()
}

/// Returns whether the style hides the element and its subtree.
pub fn is_visible(style: &LayoutStyle) -> bool {
    style.display != Display::None
}

/// Returns whether the style clips descendants to this element's bounds.
pub fn clips_content(style: &LayoutStyle) -> bool {
    style.overflow.x.is_scroll_container() || style.overflow.y.is_scroll_container()
}

/// Extension methods for constructing [`LayoutStyle`] values.
pub trait LayoutStyleExt: Sized {
    /// Creates an empty style using Taffy's defaults.
    fn style() -> Self;

    /// Creates a row flex container.
    fn flex_row() -> Self;

    /// Creates a column flex container.
    fn flex_column() -> Self;

    /// Creates a leaf with a fixed size.
    fn fixed(width: f32, height: f32) -> Self;

    /// Sets the preferred size of this node.
    fn with_size(self, width: Dimension, height: Dimension) -> Self;

    /// Sets the flex grow factor of this node.
    fn with_grow(self, grow: f32) -> Self;

    /// Sets the flex direction of this node.
    fn with_direction(self, direction: FlexDirection) -> Self;

    /// Clips descendants to this node's bounds.
    fn clipped(self) -> Self;

    /// Hides this node and its subtree from layout and interaction.
    fn hidden(self) -> Self;

    /// Positions this node absolutely using left/top offsets.
    fn absolute(self, left: f32, top: f32) -> Self;
}

impl LayoutStyleExt for LayoutStyle {
    fn style() -> Self {
        Self::default()
    }

    fn flex_row() -> Self {
        Self {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            ..Self::default()
        }
    }

    fn flex_column() -> Self {
        Self {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            ..Self::default()
        }
    }

    fn fixed(width: f32, height: f32) -> Self {
        Self::default().with_size(length(width), length(height))
    }

    fn with_size(mut self, width: Dimension, height: Dimension) -> Self {
        self.size = taffy::Size { width, height };
        self
    }

    fn with_grow(mut self, grow: f32) -> Self {
        self.flex_grow = grow;
        self
    }

    fn with_direction(mut self, direction: FlexDirection) -> Self {
        self.flex_direction = direction;
        self
    }

    fn clipped(mut self) -> Self {
        self.overflow.x = taffy::Overflow::Hidden;
        self.overflow.y = taffy::Overflow::Hidden;
        self
    }

    fn hidden(mut self) -> Self {
        self.display = Display::None;
        self
    }

    fn absolute(mut self, left: f32, top: f32) -> Self {
        self.position = Position::Absolute;
        self.inset.left = taffy::LengthPercentageAuto::length(left);
        self.inset.top = taffy::LengthPercentageAuto::length(top);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builders_produce_expected_style() {
        let style = LayoutStyle::flex_row().with_size(length(10.0), percent(50.0));
        assert_eq!(style.display, Display::Flex);
        assert_eq!(style.flex_direction, FlexDirection::Row);
        assert_eq!(style.size.width, Dimension::length(10.0));
        assert_eq!(style.size.height, Dimension::percent(0.5));
    }

    #[test]
    fn visibility_and_clipping_from_style() {
        assert!(is_visible(&LayoutStyle::style()));
        assert!(!clips_content(&LayoutStyle::style()));
        let mut hidden = LayoutStyle::style();
        hidden.display = Display::None;
        assert!(!is_visible(&hidden));
        let clipped = LayoutStyle::style().clipped();
        assert!(clips_content(&clipped));
        assert!(!is_visible(&LayoutStyle::style().hidden()));
    }

    #[test]
    fn column_and_grow() {
        let style = LayoutStyle::flex_column().with_grow(2.0);
        assert_eq!(style.flex_direction, FlexDirection::Column);
        assert_eq!(style.flex_grow, 2.0);
    }
}
