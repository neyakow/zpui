//! Text position and selection model.
//!
//! A [`TextPosition`] is a UTF-8 byte offset with an explicit
//! [`CaretAffinity`]. Byte offsets, Unicode scalar indices, grapheme indices
//! and glyph indices are deliberately **not** interchangeable here: a byte
//! offset is only a valid position when it lies on a grapheme boundary of the
//! source text, and validity is checked by [`crate::TextLayout`] methods that
//! own the text.

/// Association of a caret with one side of an ambiguous source boundary.
///
/// At most byte offsets the preceding and following graphemes are visually
/// adjacent and both affinities produce the same caret position. Two cases
/// differ:
///
/// - **Paragraph and soft-wrap boundaries**: `Upstream` renders the caret at
///   the end edge of the previous visual row, `Downstream` at the start edge
///   of the next visual row. The byte offset is identical; the row differs.
/// - **Bidi run boundaries**: the two affinities can render on opposite
///   sides of a visual gap between runs.
///
/// `Upstream` corresponds to cosmic-text's `Affinity::Before` and
/// `Downstream` to `Affinity::After`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CaretAffinity {
    /// Associate the caret with the preceding grapheme. Ordered before
    /// [`CaretAffinity::Downstream`].
    Upstream,
    /// Associate the caret with the following grapheme.
    Downstream,
}

impl CaretAffinity {
    /// Returns the opposite affinity.
    pub const fn flip(self) -> Self {
        match self {
            Self::Upstream => Self::Downstream,
            Self::Downstream => Self::Upstream,
        }
    }
}

/// A caret position in source text.
///
/// `byte` is a UTF-8 offset into the source text. It is a *candidate*
/// position: layout methods that consume it validate that it lies on a
/// grapheme boundary and normalize the affinity when only one side of the
/// boundary can render.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextPosition {
    byte: usize,
    affinity: CaretAffinity,
}

impl TextPosition {
    /// Creates a position from a byte offset and affinity.
    ///
    /// The offset is not validated here; see [`crate::TextLayout::caret`],
    /// which rejects offsets inside a character or grapheme cluster.
    pub const fn new(byte: usize, affinity: CaretAffinity) -> Self {
        Self { byte, affinity }
    }

    /// Position at the start of the text with downstream affinity.
    pub const DOC_START: Self = Self::new(0, CaretAffinity::Downstream);

    /// Returns the byte offset.
    pub const fn byte(&self) -> usize {
        self.byte
    }

    /// Returns the affinity.
    pub const fn affinity(&self) -> CaretAffinity {
        self.affinity
    }

    /// Returns the position with the affinity replaced.
    pub const fn with_affinity(self, affinity: CaretAffinity) -> Self {
        Self {
            byte: self.byte,
            affinity,
        }
    }
}

/// Direction of a selection from anchor to focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionDirection {
    /// Focus is after the anchor in source order.
    Forward,
    /// Focus is before the anchor in source order.
    Backward,
    /// Anchor and focus coincide.
    Collapsed,
}

/// A selection described by an immutable anchor and a movable focus.
///
/// The anchor does not move during keyboard or drag selection; the focus
/// follows navigation. `anchor == focus` is a collapsed selection (a caret).
///
/// Affinities on both endpoints are preserved so caret geometry at range
/// edges is unambiguous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Selection {
    anchor: TextPosition,
    focus: TextPosition,
}

impl Selection {
    /// Creates a selection from anchor and focus.
    pub const fn new(anchor: TextPosition, focus: TextPosition) -> Self {
        Self { anchor, focus }
    }

    /// Creates a collapsed selection (caret) at `position`.
    pub const fn collapsed(position: TextPosition) -> Self {
        Self {
            anchor: position,
            focus: position,
        }
    }

    /// Returns the fixed endpoint.
    pub const fn anchor(&self) -> TextPosition {
        self.anchor
    }

    /// Returns the moving endpoint.
    pub const fn focus(&self) -> TextPosition {
        self.focus
    }

    /// Returns the selection with the focus moved to `position`,
    /// keeping the anchor.
    pub const fn extend_to(&self, position: TextPosition) -> Self {
        Self {
            anchor: self.anchor,
            focus: position,
        }
    }

    /// Returns whether the selection covers no source range.
    pub fn is_collapsed(&self) -> bool {
        self.anchor.byte == self.focus.byte
    }

    /// Returns the direction from anchor to focus.
    pub fn direction(&self) -> SelectionDirection {
        match self.focus.byte.cmp(&self.anchor.byte) {
            core::cmp::Ordering::Greater => SelectionDirection::Forward,
            core::cmp::Ordering::Less => SelectionDirection::Backward,
            core::cmp::Ordering::Equal => SelectionDirection::Collapsed,
        }
    }

    /// Returns the normalized source byte range covered by the selection,
    /// with `start <= end`; the end is exclusive.
    ///
    /// Line endings between `start` and `end` are inside the selection even
    /// though no glyph renders them; [`crate::TextLayout::selection_rects`]
    /// accounts for that when producing visual rectangles.
    pub fn range(&self) -> core::ops::Range<usize> {
        self.anchor.byte.min(self.focus.byte)..self.anchor.byte.max(self.focus.byte)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affinity_orders_upstream_first_and_flips() {
        let upstream = TextPosition::new(3, CaretAffinity::Upstream);
        let downstream = TextPosition::new(3, CaretAffinity::Downstream);
        assert!(upstream < downstream);
        assert_eq!(CaretAffinity::Upstream.flip(), CaretAffinity::Downstream);
        assert_eq!(
            CaretAffinity::Downstream.flip().flip(),
            CaretAffinity::Downstream
        );
    }

    #[test]
    fn selection_range_and_direction() {
        let focus = TextPosition::new(8, CaretAffinity::Downstream);
        let anchor = TextPosition::new(2, CaretAffinity::Upstream);
        let backward = Selection::new(anchor, focus);
        assert_eq!(backward.direction(), SelectionDirection::Forward);
        assert_eq!(backward.range(), 2..8);
        assert!(!backward.is_collapsed());

        let flipped = Selection::new(focus, anchor);
        assert_eq!(flipped.direction(), SelectionDirection::Backward);
        assert_eq!(flipped.range(), 2..8);

        let caret = Selection::collapsed(focus);
        assert_eq!(caret.direction(), SelectionDirection::Collapsed);
        assert_eq!(caret.range(), 8..8);
        assert!(caret.is_collapsed());
    }

    #[test]
    fn extend_to_keeps_anchor() {
        let anchor = TextPosition::new(1, CaretAffinity::Downstream);
        let selection =
            Selection::collapsed(anchor).extend_to(TextPosition::new(5, CaretAffinity::Upstream));
        assert_eq!(selection.anchor(), anchor);
        assert_eq!(
            selection.focus(),
            TextPosition::new(5, CaretAffinity::Upstream)
        );
        assert_eq!(selection.range(), 1..5);
    }
}
