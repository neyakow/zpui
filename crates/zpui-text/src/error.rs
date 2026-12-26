//! Text subsystem errors.

/// Errors reported while loading fonts, shaping or rasterizing glyphs.
#[derive(Debug, thiserror::Error)]
pub enum TextError {
    /// A font file could not be parsed or contained no usable faces.
    #[error("invalid font data: {0}")]
    InvalidFont(String),
    /// Style parameters are outside supported ranges.
    #[error("invalid text style: {0}")]
    InvalidStyle(&'static str),
    /// shaping/layout failed inside the text engine.
    #[error("text layout failed: {0}")]
    Layout(String),
    /// Glyph rasterization failed.
    #[error("glyph rasterization failed: {0}")]
    Rasterize(String),
    /// A glyph is too large for the configured atlas.
    #[error("glyph does not fit in the atlas")]
    AtlasFull,
    /// An element binding was missing or stale.
    #[error("no text bound to element {0:?}")]
    MissingBinding(zpui_core::id::ElementId),
}
