//! Text shaping, layout and glyph rendering for ZPUI.
//!
//! This crate uses cosmic-text internally for Unicode segmentation, bidi,
//! complex-script shaping, font fallback and glyph rasterization, but its
//! public API consists of ZPUI-owned types. It has no wgpu or windowing
//! dependency. See ADR-0005, ADR-0024, ADR-0025 and ADR-0027.
//!
//! Interaction geometry ([`TextPosition`], [`Selection`], hit testing,
//! caret and selection rectangles, navigation) is pure over [`TextLayout`]
//! and consumes `zpui-input` event vocabulary; it contains no editing,
//! clipboard or IME behavior yet.

mod atlas;
mod engine;
mod error;
mod font;
mod geometry;
mod input;
mod layout;
mod paint;
mod position;
mod style;

pub use atlas::{AtlasPlacement, GlyphAtlas};
pub use engine::TextEngine;
pub use error::TextError;
pub use font::{FontDatabase, FontId};
pub use geometry::{CaretGeometry, ParagraphSpan, TextMotion};
pub use layout::{GlyphInstance, LineMetrics, TextLayout};
pub use position::{CaretAffinity, Selection, SelectionDirection, TextPosition};
pub use style::{FontFamily, TextAlign, TextStyle};
