//! Text engine: shaping, measurement caching and element bindings.

use std::collections::{HashMap, VecDeque};

use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping};
use zpui_core::geometry::Size;
use zpui_core::id::ElementId;
use zpui_layout::MeasureRequest;

use crate::atlas::GlyphAtlas;
use crate::error::TextError;
use crate::font::FontDatabase;
use crate::geometry::paragraph_spans;
use crate::layout::{GlyphInstance, LineMetrics, TextLayout};
use crate::style::{FontFamily, TextStyle};

const MAX_CACHED_LAYOUTS: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct MeasureKey {
    text: String,
    style: String,
    available_bits: u32,
}

/// Owns shaping state, measurement cache and the glyph atlas.
pub struct TextEngine {
    pub(crate) font_db: FontDatabase,
    pub(crate) font_system: cosmic_text::FontSystem,
    pub(crate) rasterizer: cosmic_text::SwashCache,
    atlas: GlyphAtlas,
    pub(crate) empty_glyphs: std::collections::HashSet<crate::atlas::AtlasKey>,
    pub(crate) scale: f32,
    pub(crate) bindings: HashMap<ElementId, (String, TextStyle)>,
    layouts: HashMap<MeasureKey, TextLayout>,
    order: VecDeque<MeasureKey>,
}

impl TextEngine {
    /// Creates an engine with an owned copy of the font database.
    pub fn new(font_db: FontDatabase) -> Self {
        let font_system =
            cosmic_text::FontSystem::new_with_locale_and_db("en-US".into(), font_db.db.clone());
        Self {
            font_db,
            font_system,
            rasterizer: cosmic_text::SwashCache::new(),
            atlas: GlyphAtlas::new(),
            empty_glyphs: std::collections::HashSet::new(),
            scale: 1.0,
            bindings: HashMap::new(),
            layouts: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    /// Sets the device scale factor used for shaping and rasterization.
    pub fn set_scale(&mut self, scale: f32) -> Result<(), TextError> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(TextError::InvalidStyle("invalid scale factor"));
        }
        if scale != self.scale {
            self.scale = scale;
            self.layouts.clear();
            self.order.clear();
            self.empty_glyphs.clear();
        }
        Ok(())
    }

    /// Returns the current scale factor.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Returns the glyph atlas.
    pub fn atlas(&self) -> &GlyphAtlas {
        &self.atlas
    }

    /// Mutably borrows the glyph atlas for upload management.
    pub fn atlas_mut(&mut self) -> &mut GlyphAtlas {
        &mut self.atlas
    }

    /// Binds text and style to an element id.
    pub fn bind(
        &mut self,
        id: ElementId,
        text: impl Into<String>,
        style: TextStyle,
    ) -> Result<(), TextError> {
        if !style.is_valid() {
            return Err(TextError::InvalidStyle("invalid text style"));
        }
        self.bindings.insert(id, (text.into(), style));
        Ok(())
    }

    /// Removes an element binding.
    pub fn unbind(&mut self, id: ElementId) {
        self.bindings.remove(&id);
    }

    /// Measures the text bound to an element for a layout request.
    ///
    /// This is directly usable as `Ui::set_measure_handler` callback logic.
    pub fn measure_element(&mut self, request: MeasureRequest, id: ElementId) -> Size {
        let Some((text, style)) = self.bindings.get(&id).cloned() else {
            return Size::ZERO;
        };
        let width = if request.known_size.width.is_finite() && request.known_size.width > 0.0 {
            Some(request.known_size.width)
        } else if request.available.width.is_finite() && request.available.width > 0.0 {
            Some(request.available.width)
        } else {
            None
        };
        self.measure(&text, &style, width)
            .map(|layout| layout.size)
            .unwrap_or(Size::ZERO)
    }

    /// Measures or shapes text, caching by text, style and available width.
    pub fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f32>,
    ) -> Result<TextLayout, TextError> {
        if !style.is_valid() {
            return Err(TextError::InvalidStyle("invalid text style"));
        }
        let key = MeasureKey {
            text: text.to_owned(),
            style: format!("{style:?}|{}", self.scale),
            available_bits: available_width.unwrap_or(f32::INFINITY).to_bits(),
        };
        if let Some(layout) = self.layouts.get(&key) {
            return Ok(layout.clone());
        }
        let layout = self.shape(text, style, available_width)?;
        if self.layouts.len() >= MAX_CACHED_LAYOUTS
            && let Some(oldest) = self.order.pop_front()
        {
            self.layouts.remove(&oldest);
        }
        self.layouts.insert(key.clone(), layout.clone());
        self.order.push_back(key);
        Ok(layout)
    }

    /// Returns the number of cached layouts.
    pub fn cached_layouts(&self) -> usize {
        self.layouts.len()
    }

    /// Clears the measurement cache (the glyph atlas is retained).
    pub fn clear_layout_cache(&mut self) {
        self.layouts.clear();
        self.order.clear();
    }

    fn attrs<'a>(&self, style: &'a TextStyle) -> Attrs<'a> {
        let mut attrs = Attrs::new();
        if let Some(family) = style.families.first() {
            attrs = attrs.family(match family {
                FontFamily::Name(name) => Family::Name(name),
                FontFamily::SansSerif => Family::SansSerif,
                FontFamily::Serif => Family::Serif,
                FontFamily::Monospace => Family::Monospace,
            });
        }
        attrs.weight(fontdb::Weight(style.weight))
    }

    fn shape(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f32>,
    ) -> Result<TextLayout, TextError> {
        let scale = self.scale;
        let metrics = Metrics::new(style.size * scale, style.line_height * scale);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        let attrs = self.attrs(style);
        {
            let mut borrowed = buffer.borrow_with(&mut self.font_system);
            borrowed.set_wrap(cosmic_text::Wrap::WordOrGlyph);
            borrowed.set_size(
                available_width.map(|width| width * scale),
                Some(1_000_000.0),
            );
            borrowed.set_text(text, &attrs, Shaping::Advanced, None);
            borrowed.shape_until_scroll(false);
        }

        // cosmic reports paragraph-local cluster offsets; map them onto
        // absolute source offsets once per paragraph.
        let paragraphs = paragraph_spans(text);
        let mut lines = Vec::new();
        let mut glyphs = Vec::new();
        let mut max_width = 0.0f32;
        let mut total_height = 0.0f32;
        for run in buffer.layout_runs() {
            let row = lines.len();
            let paragraph = paragraphs
                .get(run.line_i)
                .map(|span| span.content.clone())
                .unwrap_or(0..text.len());
            let row_glyphs = glyphs.len();
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, run.line_y), 1.0);
                glyphs.push(GlyphInstance {
                    font: self.font_db.zpui_id(glyph.font_id),
                    glyph: glyph.glyph_id,
                    x: physical.x as f32 / scale,
                    y: physical.y as f32 / scale,
                    width: glyph.w / scale,
                    height: glyph.font_size / scale,
                    cluster_start: paragraph.start + glyph.start,
                    cluster_end: paragraph.start + glyph.end,
                    line: run.line_i,
                    row,
                    bidi_level: glyph.level.number(),
                });
            }
            // Visual left edge: rows are not always flush-left (RTL
            // paragraphs are placed flush right within the wrap width).
            let x_origin = if glyphs.len() > row_glyphs {
                glyphs[row_glyphs..]
                    .iter()
                    .map(|glyph| glyph.x)
                    .fold(f32::INFINITY, f32::min)
            } else {
                0.0
            };
            // Visible source text of this row: absolute byte coverage of the
            // row's glyphs (whitespace consumed by a soft wrap is uncovered).
            let visible =
                glyphs[row_glyphs..]
                    .iter()
                    .fold(Option::<(usize, usize)>::None, |range, glyph| match range {
                        Some((start, end)) => {
                            Some((start.min(glyph.cluster_start), end.max(glyph.cluster_end)))
                        }
                        None => Some((glyph.cluster_start, glyph.cluster_end)),
                    });
            let row_text = match visible {
                Some((start, end)) if end > start => text[start..end].to_owned(),
                _ => String::new(),
            };
            lines.push(LineMetrics {
                text: row_text,
                top: run.line_top / scale,
                x_origin,
                width: run.line_w / scale,
                baseline: (run.line_y - run.line_top) / scale,
                height: run.line_height / scale,
                paragraph: run.line_i,
                rtl: run.rtl,
            });
            total_height = total_height.max((run.line_top + run.line_height) / scale);
            max_width = max_width.max(run.line_w / scale);
        }
        // Glyph-less rows have no shaping position; anchor empty RTL rows at
        // the paragraph's start edge (the right edge of the line box).
        let line_box_width = available_width.map_or(max_width, |width| width * scale) / scale;
        for line in &mut lines {
            if line.rtl && line.width == 0.0 {
                line.x_origin = line_box_width;
            }
        }
        let width = max_width;
        Ok(TextLayout {
            text: text.to_owned(),
            wrap_width: available_width,
            size: Size::new(width, total_height),
            lines,
            glyphs,
        })
    }
}
