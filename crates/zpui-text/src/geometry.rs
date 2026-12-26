//! Interaction geometry over shaped text layouts.
//!
//! Hit testing, caret rectangles, selection rectangles and navigation are
//! pure functions of a [`TextLayout`] and its source text: no engine, font
//! system or GPU state is involved, so results are deterministic and
//! testable. Positions are UTF-8 byte offsets at grapheme boundaries with an
//! explicit [`CaretAffinity`]; byte offsets, Unicode scalar indices,
//! grapheme indices and glyph indices are never assumed interchangeable.
//!
//! All x/y values are in the layout's logical coordinate space — the same
//! space as [`GlyphInstance`] positions, so caret and selection geometry can
//! be painted next to glyphs without conversion.
//!
//! Known approximations (see ADR-0027):
//!
//! - Positions inside a multi-grapheme cluster (ligature) subdivide the
//!   cluster's glyph span evenly among its graphemes, matching cosmic-text.
//! - Bytes not covered by any glyph (whitespace consumed at a soft wrap)
//!   resolve to the nearest covering row via affinity.
//! - Word motions use UAX #29 word boundaries of the paragraph content and
//!   are logical, not visual.

use core::ops::Range;

use unicode_segmentation::UnicodeSegmentation;
use zpui_core::geometry::{Point, Rect, Size};

use crate::layout::{GlyphInstance, TextLayout};
use crate::position::{CaretAffinity, Selection, TextPosition};

/// Two x positions closer than this are the same visual caret column.
///
/// Shaping positions glyphs by accumulated advances, so the meeting edges of
/// kerned adjacent glyphs can overlap by a fraction of a pixel; both
/// affinities of such a boundary are one visual column. This is a logical
/// pixel tolerance at the layout's font size; genuinely narrower steps
/// (sub-pixel advances at very small sizes) are not visited by visual
/// horizontal motion.
const COLUMN_EPSILON: f32 = 1.0;

/// Source byte ranges of one paragraph: its content and its line ending.
///
/// Ranges are absolute offsets into the source text. The ending of the final
/// paragraph is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParagraphSpan {
    /// Byte range of the paragraph content, excluding the line ending.
    pub content: Range<usize>,
    /// Byte range of the line ending (`\n`, `\r\n`, `\r` or `\n\r`); empty
    /// for the final paragraph.
    pub ending: Range<usize>,
}

impl ParagraphSpan {
    /// Returns whether the paragraph has a line ending.
    pub fn has_ending(&self) -> bool {
        self.ending.end > self.ending.start
    }
}

/// Splits source text into paragraphs the way cosmic-text does, including
/// its handling of `\r\n` and `\n\r` as single endings.
pub(crate) fn paragraph_spans(text: &str) -> Vec<ParagraphSpan> {
    let mut spans = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0usize;
    while start < text.len() {
        match text[start..].find(['\r', '\n']) {
            Some(offset) => {
                let content_end = start + offset;
                let ending_len = match bytes[content_end] {
                    b'\r' if bytes.get(content_end + 1) == Some(&b'\n') => 2,
                    b'\r' => 1,
                    _ if bytes.get(content_end + 1) == Some(&b'\r') => 2,
                    _ => 1,
                };
                spans.push(ParagraphSpan {
                    content: start..content_end,
                    ending: content_end..content_end + ending_len,
                });
                start = content_end + ending_len;
            }
            None => {
                spans.push(ParagraphSpan {
                    content: start..text.len(),
                    ending: start..start,
                });
                start = text.len();
            }
        }
    }
    // cosmic-text guarantees a trailing (possibly empty) paragraph.
    let needs_trailing_empty = match spans.last() {
        Some(last) => last.has_ending(),
        None => true,
    };
    if needs_trailing_empty {
        spans.push(ParagraphSpan {
            content: text.len()..text.len(),
            ending: text.len()..text.len(),
        });
    }
    spans
}

/// Returns whether `byte` is a grapheme boundary of `text`.
fn is_grapheme_boundary(text: &str, byte: usize) -> bool {
    if byte > text.len() {
        return false;
    }
    if byte == 0 || byte == text.len() {
        return true;
    }
    text.grapheme_indices(true).any(|(index, _)| index == byte)
}

/// Glyphs of one visual row. The engine stores glyphs contiguously per row.
fn row_glyphs(layout: &TextLayout, row: usize) -> &[GlyphInstance] {
    let start = layout.glyphs.partition_point(|glyph| glyph.row < row);
    let count = layout.glyphs[start..]
        .iter()
        .take_while(|glyph| glyph.row == row)
        .count();
    &layout.glyphs[start..start + count]
}

/// Absolute source byte range covered by a row's glyphs.
fn row_coverage(glyphs: &[GlyphInstance]) -> Range<usize> {
    let mut coverage = glyphs[0].cluster_start..glyphs[0].cluster_end;
    for glyph in &glyphs[1..] {
        coverage.start = coverage.start.min(glyph.cluster_start);
        coverage.end = coverage.end.max(glyph.cluster_end);
    }
    coverage
}

/// Visual span `(min_x, max_x)` of a set of glyphs belonging to one cluster.
fn cluster_span(glyphs: &[&GlyphInstance]) -> (f32, f32) {
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    for glyph in glyphs {
        min_x = min_x.min(glyph.x);
        max_x = max_x.max(glyph.x + glyph.width);
    }
    (min_x, max_x)
}

/// x of a boundary strictly inside a multi-grapheme cluster, subdividing the
/// cluster's visual span evenly among its graphemes.
fn cluster_interior_x(layout: &TextLayout, glyphs: &[GlyphInstance], byte: usize) -> Option<f32> {
    let glyph = glyphs
        .iter()
        .find(|glyph| glyph.cluster_start < byte && byte < glyph.cluster_end)?;
    let cluster = &layout.text[glyph.cluster_start..glyph.cluster_end];
    let total = cluster.graphemes(true).count().max(1);
    let before = layout.text[glyph.cluster_start..byte]
        .graphemes(true)
        .count();
    let cluster_glyphs: Vec<&GlyphInstance> = glyphs
        .iter()
        .filter(|other| other.cluster_start == glyph.cluster_start)
        .collect();
    let (min_x, max_x) = cluster_span(&cluster_glyphs);
    let rtl = glyph.bidi_level % 2 == 1;
    let fraction = before as f32 / total as f32;
    Some(if rtl {
        max_x - (max_x - min_x) * fraction
    } else {
        min_x + (max_x - min_x) * fraction
    })
}

/// One caret state on a visual row: a source position and its visual x.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CaretState {
    byte: usize,
    affinity: CaretAffinity,
    x: f32,
}

/// Orders two f32s, treating them as equal when NaN (state x values are
/// shaped coordinates and finite in practice).
fn cmp_f32(a: f32, b: f32) -> core::cmp::Ordering {
    a.partial_cmp(&b).unwrap_or(core::cmp::Ordering::Equal)
}

/// Enumerates every renderable caret state on a visual row.
///
/// States exist at grapheme boundaries covered by the row's glyphs; both
/// affinities are emitted where they differ visually (bidi run gaps,
/// multi-grapheme cluster interiors). Empty rows expose a single state at
/// their paragraph's content start.
fn row_caret_states(layout: &TextLayout, row: usize) -> Vec<CaretState> {
    let Some(line) = layout.lines.get(row) else {
        return Vec::new();
    };
    let glyphs = row_glyphs(layout, row);
    if glyphs.is_empty() {
        let byte = layout
            .paragraphs()
            .get(line.paragraph)
            .map_or(0, |span| span.content.start);
        return vec![CaretState {
            byte,
            affinity: CaretAffinity::Downstream,
            x: line.x_origin,
        }];
    }
    let coverage = row_coverage(glyphs);
    let mut states = Vec::new();
    let slice = &layout.text[coverage.clone()];
    for (offset, _) in slice.grapheme_indices(true) {
        push_boundary_states(layout, glyphs, coverage.start + offset, &mut states);
    }
    push_boundary_states(layout, glyphs, coverage.end, &mut states);
    states.sort_by(|a, b| {
        cmp_f32(a.x, b.x)
            .then(a.byte.cmp(&b.byte))
            .then(a.affinity.cmp(&b.affinity))
    });
    states.dedup_by(|a, b| a.byte == b.byte && a.affinity == b.affinity);
    states
}

/// Pushes the caret states that exist at one grapheme boundary of a row.
fn push_boundary_states(
    layout: &TextLayout,
    glyphs: &[GlyphInstance],
    byte: usize,
    states: &mut Vec<CaretState>,
) {
    let starting: Vec<&GlyphInstance> = glyphs
        .iter()
        .filter(|glyph| glyph.cluster_start == byte)
        .collect();
    let ending: Vec<&GlyphInstance> = glyphs
        .iter()
        .filter(|glyph| glyph.cluster_end == byte)
        .collect();
    if let Some(&first) = starting.first() {
        let (min_x, max_x) = cluster_span(&starting);
        let rtl = first.bidi_level % 2 == 1;
        states.push(CaretState {
            byte,
            affinity: CaretAffinity::Downstream,
            x: if rtl { max_x } else { min_x },
        });
    }
    if let Some(&first) = ending.first() {
        let (min_x, max_x) = cluster_span(&ending);
        let rtl = first.bidi_level % 2 == 1;
        states.push(CaretState {
            byte,
            affinity: CaretAffinity::Upstream,
            x: if rtl { min_x } else { max_x },
        });
    }
    if starting.is_empty() && ending.is_empty() {
        // Interior boundary of a multi-grapheme cluster: both affinities
        // share the subdivided x.
        if let Some(x) = cluster_interior_x(layout, glyphs, byte) {
            states.push(CaretState {
                byte,
                affinity: CaretAffinity::Downstream,
                x,
            });
            states.push(CaretState {
                byte,
                affinity: CaretAffinity::Upstream,
                x,
            });
        }
    }
}

/// Keyboard navigation motions over a [`TextLayout`].
///
/// Grapheme and word motions are **logical** (source order); visual motions
/// move between rendered caret columns and are correct for bidirectional
/// rows. See [`TextLayout::apply_motion`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextMotion {
    /// Next grapheme boundary in source order.
    GraphemeNext,
    /// Previous grapheme boundary in source order.
    GraphemePrevious,
    /// Next word boundary in source order.
    WordNext,
    /// Previous word boundary in source order.
    WordPrevious,
    /// One visual caret column to the left.
    VisualLeft,
    /// One visual caret column to the right.
    VisualRight,
    /// One visual row up, preserving the visual column.
    VisualUp,
    /// One visual row down, preserving the visual column.
    VisualDown,
    /// Visually leftmost caret state of the row.
    RowStart,
    /// Visually rightmost caret state of the row.
    RowEnd,
    /// Start of the text.
    DocumentStart,
    /// End of the text, rendered on the last visual row.
    DocumentEnd,
}

/// Geometry of a rendered caret: a vertical segment on one visual row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaretGeometry {
    /// Visual row the caret is rendered on.
    pub row: usize,
    /// x of the caret line in layout coordinates.
    pub x: f32,
    /// y of the row's top edge.
    pub top: f32,
    /// Height of the row; the caret spans `top..top + height`.
    pub height: f32,
    /// y of the row's baseline (`top + row baseline`).
    pub baseline: f32,
}

impl TextLayout {
    /// Returns the source byte ranges of every paragraph.
    ///
    /// Computed per call by scanning the source text; costs O(text length).
    pub fn paragraphs(&self) -> Vec<ParagraphSpan> {
        paragraph_spans(&self.text)
    }

    /// Snaps a byte offset onto the containing grapheme's start boundary.
    ///
    /// Offsets past the end of the text return the text length. Use this to
    /// heal stale positions (for example after text changed) before calling
    /// [`TextLayout::caret`], which rejects non-boundary offsets.
    pub fn snap_to_grapheme(&self, byte: usize) -> usize {
        if byte >= self.text.len() {
            return self.text.len();
        }
        let mut boundary = 0usize;
        for (index, _) in self.text.grapheme_indices(true) {
            if index > byte {
                break;
            }
            boundary = index;
        }
        boundary
    }

    /// Maps a layout-space point to a text position.
    ///
    /// Deterministic and total: points above the first row resolve to the
    /// document start, points below the last row to the document end, and
    /// points left of / right of a row's edges resolve to that row's
    /// logical start / end according to its paragraph direction. NaN
    /// coordinates behave like negative infinity; infinities select the
    /// matching extreme.
    pub fn hit_test(&self, point: Point) -> TextPosition {
        if self.lines.is_empty() {
            return TextPosition::DOC_START;
        }
        let y = if point.y.is_nan() {
            f32::NEG_INFINITY
        } else {
            point.y
        };
        let x = if point.x.is_nan() {
            f32::NEG_INFINITY
        } else {
            point.x
        };
        let first = &self.lines[0];
        if y < first.top {
            return TextPosition::DOC_START;
        }
        let last_index = self.lines.len() - 1;
        let last = &self.lines[last_index];
        if y >= last.top + last.height {
            return self.document_end_position();
        }
        let row = self
            .lines
            .iter()
            .position(|line| y >= line.top && y < line.top + line.height)
            .unwrap_or(last_index);
        self.hit_test_row(row, x)
    }

    /// Maps a point known to be vertically inside a row to a position.
    fn hit_test_row(&self, row: usize, x: f32) -> TextPosition {
        let line = &self.lines[row];
        let glyphs = row_glyphs(self, row);
        if glyphs.is_empty() {
            let byte = self
                .paragraphs()
                .get(line.paragraph)
                .map_or(0, |span| span.content.start);
            return TextPosition::new(byte, CaretAffinity::Downstream);
        }
        let coverage = row_coverage(glyphs);
        let left = line.x_origin;
        let right = line.x_origin + line.width;
        // Beyond a row edge: resolve to the logical start or end according
        // to paragraph direction.
        if line.rtl {
            if x > right {
                return TextPosition::new(coverage.start, CaretAffinity::Downstream);
            }
        } else if x < left {
            return TextPosition::new(coverage.start, CaretAffinity::Downstream);
        }
        for glyph in glyphs {
            if x >= glyph.x && x <= glyph.x + glyph.width {
                return self.hit_test_glyph(glyph, x);
            }
        }
        if !line.rtl && x > right {
            return TextPosition::new(coverage.end, CaretAffinity::Upstream);
        }
        if line.rtl && x < left {
            return TextPosition::new(coverage.end, CaretAffinity::Upstream);
        }
        // Interior gap (for example kerning): snap to the nearest glyph's
        // edge, mapping that edge to the boundary it represents.
        let nearest = glyphs
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| cmp_f32(distance_to_span(a, x), distance_to_span(b, x)))
            .map(|(index, _)| index)
            .unwrap_or(0);
        let glyph = &glyphs[nearest];
        let rtl = glyph.bidi_level % 2 == 1;
        if x < glyph.x {
            return if rtl {
                TextPosition::new(glyph.cluster_end, CaretAffinity::Upstream)
            } else {
                TextPosition::new(glyph.cluster_start, CaretAffinity::Downstream)
            };
        }
        if rtl {
            TextPosition::new(glyph.cluster_start, CaretAffinity::Downstream)
        } else {
            TextPosition::new(glyph.cluster_end, CaretAffinity::Upstream)
        }
    }

    /// Maps an x within a glyph's span to a position, subdividing
    /// multi-grapheme clusters evenly across the glyph (the same
    /// approximation cosmic-text makes when hit testing ligatures).
    fn hit_test_glyph(&self, glyph: &GlyphInstance, x: f32) -> TextPosition {
        let cluster = &self.text[glyph.cluster_start..glyph.cluster_end];
        let total = cluster.grapheme_indices(true).count().max(1);
        let cell_w = glyph.width / total as f32;
        let mut cell_x = glyph.x;
        let rtl = glyph.bidi_level % 2 == 1;
        for (offset, grapheme) in cluster.grapheme_indices(true) {
            if x >= cell_x && x <= cell_x + cell_w {
                let right_half = x >= cell_x + cell_w / 2.0;
                return if right_half != rtl {
                    TextPosition::new(
                        glyph.cluster_start + offset + grapheme.len(),
                        CaretAffinity::Upstream,
                    )
                } else {
                    TextPosition::new(glyph.cluster_start + offset, CaretAffinity::Downstream)
                };
            }
            cell_x += cell_w;
        }
        // Rounding edge case: fall back to glyph halves.
        let right_half = x >= glyph.x + glyph.width / 2.0;
        if right_half != rtl {
            TextPosition::new(glyph.cluster_end, CaretAffinity::Upstream)
        } else {
            TextPosition::new(glyph.cluster_start, CaretAffinity::Downstream)
        }
    }

    /// Returns the caret geometry for a text position, or `None` when the
    /// position cannot render: byte offsets past the end of the text or
    /// inside a character / grapheme cluster have no caret.
    ///
    /// The affinity is normalized first: `Upstream` is only renderable when
    /// something precedes the byte (a content glyph or a line ending), and
    /// `Downstream` only when something follows (a content glyph or an empty
    /// paragraph). At paragraph and soft-wrap boundaries the two affinities
    /// render on different rows; at bidi run boundaries they can render on
    /// opposite sides of a visual gap.
    pub fn caret(&self, position: TextPosition) -> Option<CaretGeometry> {
        if self.lines.is_empty() {
            return None;
        }
        let byte = position.byte();
        if byte > self.text.len() || !is_grapheme_boundary(&self.text, byte) {
            return None;
        }
        let paragraphs = self.paragraphs();
        // Bytes strictly inside a paragraph's content are always renderable:
        // they may lie inside a multi-grapheme cluster (ligature interior)
        // or in whitespace a soft wrap consumed; both affinities resolve to
        // caret geometry via the containing cluster or the nearest
        // covering row.
        let strictly_inside = paragraphs
            .iter()
            .any(|span| span.content.start < byte && byte < span.content.end);
        let downstream_possible = self.glyphs.iter().any(|glyph| glyph.cluster_start == byte)
            || paragraphs.iter().any(|span| span.content.start == byte)
            || strictly_inside;
        let upstream_possible = self.glyphs.iter().any(|glyph| glyph.cluster_end == byte)
            || paragraphs
                .iter()
                .any(|span| span.has_ending() && span.ending.end == byte)
            || strictly_inside;
        if !downstream_possible && !upstream_possible {
            return None;
        }
        let mut affinity = position.affinity();
        if affinity == CaretAffinity::Downstream && !downstream_possible {
            affinity = CaretAffinity::Upstream;
        } else if affinity == CaretAffinity::Upstream && !upstream_possible {
            affinity = CaretAffinity::Downstream;
        }
        if affinity == CaretAffinity::Downstream {
            self.caret_downstream(byte, &paragraphs)
        } else {
            self.caret_upstream(byte, &paragraphs)
        }
    }

    /// Caret geometry with downstream affinity: the following glyph's
    /// leading edge, the next paragraph's first row, or the nearest
    /// covering row after an uncovered byte.
    fn caret_downstream(&self, byte: usize, paragraphs: &[ParagraphSpan]) -> Option<CaretGeometry> {
        if let Some(glyph) = self.glyphs.iter().find(|glyph| glyph.cluster_start == byte) {
            let glyphs = row_glyphs(self, glyph.row);
            let cluster: Vec<&GlyphInstance> = glyphs
                .iter()
                .filter(|other| other.cluster_start == byte)
                .collect();
            let (min_x, max_x) = cluster_span(&cluster);
            let rtl = glyph.bidi_level % 2 == 1;
            return self.caret_geometry(glyph.row, if rtl { max_x } else { min_x });
        }
        if let Some(glyph) = self
            .glyphs
            .iter()
            .find(|glyph| glyph.cluster_start < byte && byte < glyph.cluster_end)
            && let Some(x) = cluster_interior_x(self, row_glyphs(self, glyph.row), byte)
        {
            return self.caret_geometry(glyph.row, x);
        }
        if let Some(index) = paragraphs
            .iter()
            .position(|span| span.content.start == byte)
            && let Some(row) = self.paragraph_rows(index).first().copied()
        {
            return self.row_edge_caret(row, true);
        }
        self.fallback_caret(byte, true, paragraphs)
    }

    /// Caret geometry with upstream affinity: the preceding glyph's
    /// trailing edge, the previous paragraph's line ending rendered at its
    /// last row's end edge, or the nearest covering row before an uncovered
    /// byte.
    fn caret_upstream(&self, byte: usize, paragraphs: &[ParagraphSpan]) -> Option<CaretGeometry> {
        if let Some(glyph) = self
            .glyphs
            .iter()
            .rev()
            .find(|glyph| glyph.cluster_end == byte)
        {
            let glyphs = row_glyphs(self, glyph.row);
            let cluster: Vec<&GlyphInstance> = glyphs
                .iter()
                .filter(|other| other.cluster_end == byte)
                .collect();
            let (min_x, max_x) = cluster_span(&cluster);
            let rtl = glyph.bidi_level % 2 == 1;
            return self.caret_geometry(glyph.row, if rtl { min_x } else { max_x });
        }
        if let Some(glyph) = self
            .glyphs
            .iter()
            .find(|glyph| glyph.cluster_start < byte && byte < glyph.cluster_end)
            && let Some(x) = cluster_interior_x(self, row_glyphs(self, glyph.row), byte)
        {
            return self.caret_geometry(glyph.row, x);
        }
        if let Some(index) = paragraphs
            .iter()
            .position(|span| span.has_ending() && span.ending.end == byte)
            && let Some(row) = self.paragraph_rows(index).last().copied()
        {
            return self.row_edge_caret(row, false);
        }
        self.fallback_caret(byte, false, paragraphs)
    }

    /// Caret at the start (downstream) or end (upstream) edge of a row.
    fn row_edge_caret(&self, row: usize, start: bool) -> Option<CaretGeometry> {
        let line = self.lines.get(row)?;
        let x = if line.rtl {
            if start {
                line.x_origin + line.width
            } else {
                line.x_origin
            }
        } else if start {
            line.x_origin
        } else {
            line.x_origin + line.width
        };
        self.caret_geometry(row, x)
    }

    /// Resolves a byte inside a paragraph that no glyph covers (whitespace
    /// consumed at a soft wrap) to the nearest covering row.
    fn fallback_caret(
        &self,
        byte: usize,
        downstream: bool,
        paragraphs: &[ParagraphSpan],
    ) -> Option<CaretGeometry> {
        let index = paragraphs
            .iter()
            .position(|span| span.content.start <= byte && byte <= span.content.end)?;
        let rows: Vec<usize> = self.paragraph_rows(index);
        let covering: Vec<usize> = rows
            .iter()
            .copied()
            .filter(|row| {
                let glyphs = row_glyphs(self, *row);
                !glyphs.is_empty()
            })
            .collect();
        if covering.is_empty() {
            // Paragraph renders as a single empty row.
            return rows
                .last()
                .and_then(|row| self.row_edge_caret(*row, downstream));
        }
        if downstream {
            let row = covering
                .iter()
                .copied()
                .find(|row| row_coverage(row_glyphs(self, *row)).start >= byte);
            match row {
                Some(row) => self.row_edge_caret(row, true),
                None => covering
                    .last()
                    .and_then(|row| self.row_edge_caret(*row, false)),
            }
        } else {
            let row = covering
                .iter()
                .rev()
                .copied()
                .find(|row| row_coverage(row_glyphs(self, *row)).end <= byte);
            match row {
                Some(row) => self.row_edge_caret(row, false),
                None => covering
                    .first()
                    .and_then(|row| self.row_edge_caret(*row, true)),
            }
        }
    }

    /// Assembles caret geometry from a row and x position.
    fn caret_geometry(&self, row: usize, x: f32) -> Option<CaretGeometry> {
        let line = self.lines.get(row)?;
        Some(CaretGeometry {
            row,
            x,
            top: line.top,
            height: line.height,
            baseline: line.top + line.baseline,
        })
    }

    /// Visual row indices belonging to a paragraph, in order.
    fn paragraph_rows(&self, paragraph: usize) -> Vec<usize> {
        self.lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.paragraph == paragraph)
            .map(|(index, _)| index)
            .collect()
    }

    /// Position rendered on the last visual row: the end of the text, with
    /// downstream affinity when the text ends with a line ending (the final
    /// paragraph is empty and starts at the end offset).
    fn document_end_position(&self) -> TextPosition {
        let len = self.text.len();
        let ends_with_ending = self
            .paragraphs()
            .last()
            .is_some_and(|span| span.content.is_empty() && !span.has_ending());
        let affinity = if ends_with_ending {
            CaretAffinity::Downstream
        } else {
            CaretAffinity::Upstream
        };
        TextPosition::new(len, affinity)
    }

    /// Returns visual rectangles covering a selection, in row order.
    ///
    /// One logical selection can produce multiple rectangles: one per
    /// touched visual row, and several per row for bidirectional content
    /// where selected graphemes are visually disjoint. Rows without glyphs
    /// (empty lines) inside the range produce a full-width bar. Line
    /// endings inside the range extend the trailing edge of their row's
    /// rectangle to the line box width.
    ///
    /// Returns an empty vector for collapsed selections and for selections
    /// whose endpoints are not grapheme boundaries of the source text.
    pub fn selection_rects(&self, selection: Selection) -> Vec<Rect> {
        let range = selection.range();
        if range.start == range.end
            || range.end > self.text.len()
            || !is_grapheme_boundary(&self.text, range.start)
            || !is_grapheme_boundary(&self.text, range.end)
        {
            return Vec::new();
        }
        let paragraphs = self.paragraphs();
        let line_box = self.wrap_width.unwrap_or(self.size.width).max(0.0);
        // Last visual row of each paragraph (rows are in paragraph order).
        let mut last_row_of: Vec<usize> = Vec::new();
        for (index, line) in self.lines.iter().enumerate() {
            if last_row_of.len() <= line.paragraph {
                last_row_of.resize(line.paragraph + 1, index);
            }
            last_row_of[line.paragraph] = index;
        }
        let mut rects = Vec::new();
        for (row_index, line) in self.lines.iter().enumerate() {
            let glyphs = row_glyphs(self, row_index);
            if glyphs.is_empty() {
                let Some(span) = paragraphs.get(line.paragraph) else {
                    continue;
                };
                let byte = span.content.start;
                if range.start < byte && byte < range.end {
                    rects.push(Rect::new(
                        Point::new(0.0, line.top),
                        Size::new(line_box, line.height),
                    ));
                }
                continue;
            }
            let mut spans: Vec<(f32, f32)> = Vec::new();
            let mut current: Option<(f32, f32)> = None;
            for glyph in glyphs {
                let cluster = &self.text[glyph.cluster_start..glyph.cluster_end];
                let total = cluster.grapheme_indices(true).count().max(1);
                let cell_w = glyph.width / total as f32;
                let mut cell_x = glyph.x;
                for (offset, grapheme) in cluster.grapheme_indices(true) {
                    let start = glyph.cluster_start + offset;
                    let end = start + grapheme.len();
                    if end > range.start && start < range.end {
                        current = Some(match current {
                            Some((min_x, max_x)) => (min_x.min(cell_x), max_x.max(cell_x + cell_w)),
                            None => (cell_x, cell_x + cell_w),
                        });
                    } else if let Some((min_x, max_x)) = current.take() {
                        push_span(&mut spans, min_x, max_x);
                    }
                    cell_x += cell_w;
                }
            }
            if let Some((min_x, max_x)) = current.take() {
                push_span(&mut spans, min_x, max_x);
            }
            // Extend the row's trailing side when its line ending is inside
            // the selection (the ending itself has no glyph). Glyphs are
            // stored in visual order, so the row's trailing span is the
            // last one for both directions.
            let is_last_row = last_row_of.get(line.paragraph) == Some(&row_index);
            let ending_selected = paragraphs.get(line.paragraph).is_some_and(|span| {
                span.has_ending() && span.ending.start < range.end && range.start < span.ending.end
            });
            if is_last_row && ending_selected {
                if line.rtl {
                    let min_x = line.x_origin + line.width - line_box;
                    match spans.last_mut() {
                        Some(last) => last.0 = last.0.min(min_x),
                        None => spans.push((min_x, line.x_origin + line.width)),
                    }
                } else {
                    let max_x = line.x_origin + line_box;
                    match spans.last_mut() {
                        Some(last) => last.1 = last.1.max(max_x),
                        None => spans.push((line.x_origin + line.width, max_x)),
                    }
                }
            }
            for (min_x, max_x) in spans {
                rects.push(Rect::new(
                    Point::new(min_x, line.top),
                    Size::new(max_x - min_x, line.height),
                ));
            }
        }
        rects
    }

    /// Applies a navigation motion to a position.
    ///
    /// Returns the new position with a normalized, renderable affinity, or
    /// `None` when the motion cannot move (for example [`TextMotion::VisualUp`]
    /// from the first row, or [`TextMotion::GraphemeNext`] at the end of the
    /// text). Invalid input positions (not on a grapheme boundary) return
    /// `None`.
    pub fn apply_motion(&self, motion: TextMotion, position: TextPosition) -> Option<TextPosition> {
        match motion {
            TextMotion::DocumentStart => Some(TextPosition::DOC_START),
            TextMotion::DocumentEnd => Some(self.document_end_position()),
            TextMotion::GraphemeNext => {
                self.validate(position)?;
                // grapheme_indices yields cluster starts only; the text end
                // is also a boundary.
                let next = self
                    .text
                    .grapheme_indices(true)
                    .map(|(index, _)| index)
                    .chain(core::iter::once(self.text.len()))
                    .filter(|index| *index > position.byte())
                    .min()?;
                Some(TextPosition::new(next, CaretAffinity::Downstream))
            }
            TextMotion::GraphemePrevious => {
                self.validate(position)?;
                let previous = self
                    .text
                    .grapheme_indices(true)
                    .map(|(index, _)| index)
                    .filter(|index| *index < position.byte())
                    .max()?;
                Some(TextPosition::new(previous, CaretAffinity::Upstream))
            }
            TextMotion::WordNext => self.word_motion(position, true),
            TextMotion::WordPrevious => self.word_motion(position, false),
            TextMotion::VisualLeft => self.visual_horizontal(position, false),
            TextMotion::VisualRight => self.visual_horizontal(position, true),
            TextMotion::VisualUp => self.visual_vertical(position, false),
            TextMotion::VisualDown => self.visual_vertical(position, true),
            TextMotion::RowStart | TextMotion::RowEnd => {
                let geometry = self.caret(position)?;
                let states = row_caret_states(self, geometry.row);
                let chosen = if motion == TextMotion::RowStart {
                    // Smallest x wins; ties prefer the earliest byte and the
                    // downstream state.
                    states.iter().min_by(|a, b| {
                        cmp_f32(a.x, b.x)
                            .then(a.byte.cmp(&b.byte))
                            .then(b.affinity.cmp(&a.affinity))
                    })
                } else {
                    // Largest x wins; ties prefer the latest byte and the
                    // upstream state.
                    states.iter().min_by(|a, b| {
                        cmp_f32(b.x, a.x)
                            .then(b.byte.cmp(&a.byte))
                            .then(a.affinity.cmp(&b.affinity))
                    })
                };
                chosen.map(|state| TextPosition::new(state.byte, state.affinity))
            }
        }
    }

    /// Returns the position if it is renderable, otherwise `None`.
    fn validate(&self, position: TextPosition) -> Option<()> {
        if position.byte() <= self.text.len() && is_grapheme_boundary(&self.text, position.byte()) {
            Some(())
        } else {
            None
        }
    }

    /// Logical word motion inside the position's paragraph, crossing
    /// paragraph boundaries at their edges.
    fn word_motion(&self, position: TextPosition, next: bool) -> Option<TextPosition> {
        self.validate(position)?;
        let byte = position.byte();
        let paragraphs = self.paragraphs();
        if next && byte >= self.text.len() {
            return None;
        }
        if !next && byte == 0 {
            return None;
        }
        let index = if next {
            // Paragraph containing the byte, or the next one at a boundary.
            paragraphs
                .iter()
                .position(|span| span.content.start <= byte && byte < span.content.end)
                .or_else(|| {
                    paragraphs
                        .iter()
                        .position(|span| span.content.end == byte && span.has_ending())
                        .and_then(|index| index.checked_add(1))
                })?
        } else {
            paragraphs
                .iter()
                .position(|span| span.content.start < byte && byte <= span.content.end)
                .or_else(|| {
                    paragraphs
                        .iter()
                        .position(|span| span.content.start == byte)
                        .and_then(|index| index.checked_sub(1))
                })?
        };
        let span = paragraphs.get(index)?;
        let content = &self.text[span.content.clone()];
        if next {
            if byte >= span.content.end {
                return Some(TextPosition::new(
                    span.content.start,
                    CaretAffinity::Downstream,
                ));
            }
            let offset = (byte - span.content.start).min(content.len());
            let target = content
                .unicode_word_indices()
                .map(|(start, word)| start + word.len())
                .find(|end| *end > offset)
                .unwrap_or(content.len());
            Some(TextPosition::new(
                span.content.start + target,
                CaretAffinity::Upstream,
            ))
        } else {
            if byte <= span.content.start {
                return Some(TextPosition::new(span.content.end, CaretAffinity::Upstream));
            }
            let offset = (byte - span.content.start).min(content.len());
            let target = content
                .unicode_word_indices()
                .map(|(start, _)| start)
                .filter(|start| *start < offset)
                .max()
                .unwrap_or(0);
            Some(TextPosition::new(
                span.content.start + target,
                CaretAffinity::Downstream,
            ))
        }
    }

    /// Visual horizontal motion: moves to the caret state whose x is the
    /// nearest strictly smaller (left) or larger (right) x on the row. At
    /// the row's visual edge the motion wraps to the adjacent row's far
    /// edge. Correct for bidirectional rows because candidates are ordered
    /// by rendered position, not source order.
    fn visual_horizontal(&self, position: TextPosition, right: bool) -> Option<TextPosition> {
        let geometry = self.caret(position)?;
        let states = row_caret_states(self, geometry.row);
        let mut candidates: Vec<CaretState> = states
            .iter()
            .filter(|state| {
                if right {
                    state.x > geometry.x + COLUMN_EPSILON
                } else {
                    state.x < geometry.x - COLUMN_EPSILON
                }
            })
            .copied()
            .collect();
        // Order by the target column; ties prefer the smaller byte, then
        // the smaller affinity.
        candidates.sort_by(|a, b| {
            let (a_x, b_x) = if right { (a.x, b.x) } else { (b.x, a.x) };
            cmp_f32(a_x, b_x)
                .then(a.byte.cmp(&b.byte))
                .then(a.affinity.cmp(&b.affinity))
        });
        if let Some(state) = candidates.first() {
            return Some(TextPosition::new(state.byte, state.affinity));
        }
        // Wrap across rows at the visual edge: the far edge state of the
        // adjacent row.
        let row = if right {
            geometry.row.checked_add(1)?
        } else {
            geometry.row.checked_sub(1)?
        };
        let states = row_caret_states(self, row);
        let mut candidates = states;
        candidates.sort_by(|a, b| {
            let (a_x, b_x) = if right { (a.x, b.x) } else { (b.x, a.x) };
            cmp_f32(a_x, b_x)
                .then(a.byte.cmp(&b.byte))
                .then(a.affinity.cmp(&b.affinity))
        });
        let state = candidates.first()?;
        Some(TextPosition::new(state.byte, state.affinity))
    }

    /// Visual vertical motion: moves to the adjacent row and picks the
    /// caret state nearest to the current visual column. Empty rows resolve
    /// to their paragraph start.
    fn visual_vertical(&self, position: TextPosition, down: bool) -> Option<TextPosition> {
        let geometry = self.caret(position)?;
        let row = if down {
            let next = geometry.row.checked_add(1)?;
            (next < self.lines.len()).then_some(next)?
        } else {
            geometry.row.checked_sub(1)?
        };
        let states = row_caret_states(self, row);
        states
            .into_iter()
            .min_by(|a, b| {
                let a_distance = (a.x - geometry.x).abs();
                let b_distance = (b.x - geometry.x).abs();
                cmp_f32(a_distance, b_distance)
                    .then(a.byte.cmp(&b.byte))
                    .then(a.affinity.cmp(&b.affinity))
            })
            .map(|state| TextPosition::new(state.byte, state.affinity))
    }
}

/// Distance from x to a glyph's visual span (zero when inside).
fn distance_to_span(glyph: &GlyphInstance, x: f32) -> f32 {
    if x < glyph.x {
        glyph.x - x
    } else if x > glyph.x + glyph.width {
        x - (glyph.x + glyph.width)
    } else {
        0.0
    }
}

/// Pushes a merged selection span, dropping zero-width ones.
fn push_span(spans: &mut Vec<(f32, f32)>, min_x: f32, max_x: f32) {
    if max_x > min_x {
        spans.push((min_x, max_x));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraph_spans_split_all_ending_kinds() {
        let spans = paragraph_spans("LF\nCRLF\r\nCR\rLFCR\n\rNONE");
        assert_eq!(spans.len(), 5);
        assert_eq!(spans[0].content, 0..2);
        assert_eq!(spans[0].ending, 2..3);
        assert_eq!(spans[1].content, 3..7);
        assert_eq!(spans[1].ending, 7..9);
        assert_eq!(spans[2].content, 9..11);
        assert_eq!(spans[2].ending, 11..12);
        assert_eq!(spans[3].content, 12..16);
        assert_eq!(spans[3].ending, 16..18);
        assert_eq!(spans[4].content, 18..22);
        assert!(!spans[4].has_ending());
    }

    #[test]
    fn paragraph_spans_cover_empty_and_trailing_text() {
        assert_eq!(
            paragraph_spans(""),
            vec![ParagraphSpan {
                content: 0..0,
                ending: 0..0,
            }]
        );
        let spans = paragraph_spans("a\n");
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].ending, 1..2);
        assert!(spans[1].content.is_empty());
        assert_eq!(paragraph_spans("\n\n").len(), 3);
    }

    #[test]
    fn grapheme_boundary_rejects_combining_interiors() {
        // e + combining acute is one grapheme over three bytes.
        let text = "e\u{301}f";
        assert!(is_grapheme_boundary(text, 0));
        assert!(is_grapheme_boundary(text, 3));
        assert!(is_grapheme_boundary(text, 4));
        assert!(!is_grapheme_boundary(text, 1));
        assert!(!is_grapheme_boundary(text, 2));
        assert!(!is_grapheme_boundary(text, 5));
    }
}
