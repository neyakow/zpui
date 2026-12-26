//! Text shaping, layout and glyph rendering for ZPUI.
//!
//! This crate uses cosmic-text internally for Unicode segmentation, bidi,
//! complex-script shaping, font fallback and glyph rasterization, but its
//! public API consists of ZPUI-owned types. It has no wgpu or windowing
//! dependency. See ADR-0005 and ADR-0024.

mod atlas;
mod engine;
mod error;
mod font;
mod layout;
mod paint;
mod style;

pub use atlas::{AtlasPlacement, GlyphAtlas};
pub use engine::TextEngine;
pub use error::TextError;
pub use font::{FontDatabase, FontId};
pub use layout::{GlyphInstance, LineMetrics, TextLayout};
pub use style::{FontFamily, TextAlign, TextStyle};
