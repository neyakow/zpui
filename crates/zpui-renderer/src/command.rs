//! Ordered, backend-neutral draw commands.

use zpui_core::color::Color;
use zpui_core::geometry::Rect;

use crate::error::RenderError;

/// Handle for a backend texture used by a textured quad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureId(u64);

impl TextureId {
    /// A handle that never refers to a real texture.
    pub const INVALID: Self = Self(0);

    /// Creates a handle. Backends choose the numeric value.
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the raw value.
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// Returns whether the handle is valid.
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

/// Normalized texture coordinates with a top-left origin.
///
/// `(0, 0)` is the top-left of the texture and `(1, 1)` its bottom-right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UvRect {
    /// Left UV coordinate.
    pub min_x: f32,
    /// Top UV coordinate.
    pub min_y: f32,
    /// Right UV coordinate.
    pub max_x: f32,
    /// Bottom UV coordinate.
    pub max_y: f32,
}

impl UvRect {
    /// Creates a UV rectangle.
    pub const fn new(min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> Self {
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    /// Returns the full texture.
    pub const FULL: Self = Self::new(0.0, 0.0, 1.0, 1.0);

    fn is_valid(self) -> bool {
        self.min_x.is_finite()
            && self.min_y.is_finite()
            && self.max_x.is_finite()
            && self.max_y.is_finite()
            && (0.0..=1.0).contains(&self.min_x)
            && (0.0..=1.0).contains(&self.min_y)
            && (0.0..=1.0).contains(&self.max_x)
            && (0.0..=1.0).contains(&self.max_y)
            && self.max_x > self.min_x
            && self.max_y > self.min_y
    }
}

/// One command in an ordered draw list.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawCommand {
    /// Pushes a logical clip region; later draws are scoped to it.
    PushClip(Rect),
    /// Pops the most recent clip region.
    PopClip,
    /// Fills a rectangle with a solid sRGBA color.
    FillRect {
        /// Logical destination rectangle.
        rect: Rect,
        /// Fill color.
        color: Color,
    },
    /// Draws four solid edges inside a rectangle.
    Border {
        /// Logical outer rectangle.
        rect: Rect,
        /// Border color.
        color: Color,
        /// Border thickness in logical pixels.
        width: f32,
    },
    /// Draws a textured rectangle.
    TexturedQuad {
        /// Logical destination rectangle.
        rect: Rect,
        /// Texture to sample.
        texture: TextureId,
        /// Normalized source rectangle.
        uv: UvRect,
        /// Color multiplier applied to sampled texels.
        tint: Color,
    },
}

fn valid_rect(rect: Rect) -> bool {
    rect.origin.is_finite() && rect.size.is_valid() && !rect.size.is_empty()
}

/// An ordered sequence of draw commands plus a clear color.
///
/// Commands are executed in insertion order. Clip regions affect all later
/// commands until popped; the backend converts them to physical scissor
/// rectangles after applying the viewport's scale factor.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawList {
    /// Color used to clear the render target at frame start.
    pub clear_color: Color,
    commands: Vec<DrawCommand>,
}

impl DrawList {
    /// Creates a draw list with a clear color.
    pub fn new(clear_color: Color) -> Self {
        Self {
            clear_color,
            commands: Vec::new(),
        }
    }

    /// Returns the commands in insertion order.
    pub fn commands(&self) -> &[DrawCommand] {
        &self.commands
    }

    /// Returns whether no commands are queued.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Returns the command count.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// Appends a clip push.
    pub fn push_clip(&mut self, rect: Rect) -> &mut Self {
        self.commands.push(DrawCommand::PushClip(rect));
        self
    }

    /// Appends a clip pop.
    pub fn pop_clip(&mut self) -> &mut Self {
        self.commands.push(DrawCommand::PopClip);
        self
    }

    /// Appends a solid rectangle.
    pub fn fill_rect(&mut self, rect: Rect, color: Color) -> &mut Self {
        self.commands.push(DrawCommand::FillRect { rect, color });
        self
    }

    /// Appends a border.
    pub fn border(&mut self, rect: Rect, color: Color, width: f32) -> &mut Self {
        self.commands
            .push(DrawCommand::Border { rect, color, width });
        self
    }

    /// Appends a textured quad.
    pub fn textured_quad(&mut self, rect: Rect, texture: TextureId, uv: UvRect) -> &mut Self {
        self.textured_quad_tinted(rect, texture, uv, Color::WHITE)
    }

    /// Appends a textured quad with a color multiplier.
    pub fn textured_quad_tinted(
        &mut self,
        rect: Rect,
        texture: TextureId,
        uv: UvRect,
        tint: Color,
    ) -> &mut Self {
        self.commands.push(DrawCommand::TexturedQuad {
            rect,
            texture,
            uv,
            tint,
        });
        self
    }

    /// Validate command geometry and a balanced clip stack.
    pub fn validate(&self) -> Result<(), RenderError> {
        let mut depth = 0usize;
        for (index, command) in self.commands.iter().enumerate() {
            let invalid = || RenderError::InvalidCommand {
                index,
                reason: "invalid geometry or parameters",
            };
            match *command {
                DrawCommand::PushClip(rect) => {
                    if !valid_rect(rect) {
                        return Err(invalid());
                    }
                    depth += 1;
                }
                DrawCommand::PopClip => {
                    depth = depth
                        .checked_sub(1)
                        .ok_or(RenderError::UnbalancedClipStack)?;
                }
                DrawCommand::FillRect { rect, .. } => {
                    if !valid_rect(rect) {
                        return Err(invalid());
                    }
                }
                DrawCommand::Border { rect, width, .. } => {
                    if !valid_rect(rect) || !width.is_finite() || width < 0.0 {
                        return Err(invalid());
                    }
                }
                DrawCommand::TexturedQuad {
                    rect, texture, uv, ..
                } => {
                    if !valid_rect(rect) || !texture.is_valid() || !uv.is_valid() {
                        return Err(invalid());
                    }
                }
            }
        }
        if depth != 0 {
            return Err(RenderError::UnbalancedClipStack);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zpui_core::geometry::{Point, Size};

    fn rect() -> Rect {
        Rect::new(Point::new(1.0, 2.0), Size::new(3.0, 4.0))
    }

    #[test]
    fn ordered_builder_preserves_commands() {
        let mut list = DrawList::new(Color::BLACK);
        list.push_clip(rect())
            .fill_rect(rect(), Color::WHITE)
            .border(rect(), Color::rgb(255, 0, 0), 1.0)
            .textured_quad(rect(), TextureId::new(1), UvRect::FULL)
            .pop_clip();
        assert_eq!(list.len(), 5);
        assert!(list.commands()[0] == DrawCommand::PushClip(rect()));
        assert!(matches!(list.commands()[1], DrawCommand::FillRect { .. }));
        assert!(matches!(list.commands()[2], DrawCommand::Border { .. }));
        assert!(matches!(
            list.commands()[3],
            DrawCommand::TexturedQuad { .. }
        ));
        assert_eq!(list.commands()[4], DrawCommand::PopClip);
        list.validate().unwrap();
    }

    #[test]
    fn validation_rejects_unbalanced_clips_and_bad_geometry() {
        let mut list = DrawList::new(Color::BLACK);
        list.push_clip(rect());
        assert!(matches!(
            list.validate(),
            Err(RenderError::UnbalancedClipStack)
        ));
        list.pop_clip();
        list.push_clip(Rect::new(Point::new(0.0, 0.0), Size::new(f32::NAN, 1.0)));
        list.pop_clip();
        assert!(matches!(
            list.validate(),
            Err(RenderError::InvalidCommand { .. })
        ));
    }

    #[test]
    fn textured_quad_requires_texture_and_uv() {
        let mut list = DrawList::new(Color::BLACK);
        list.textured_quad(rect(), TextureId::INVALID, UvRect::FULL);
        assert!(matches!(
            list.validate(),
            Err(RenderError::InvalidCommand { .. })
        ));
        let mut list = DrawList::new(Color::BLACK);
        list.textured_quad(rect(), TextureId::new(7), UvRect::new(0.8, 0.0, 0.2, 1.0));
        assert!(list.validate().is_err());
    }
}
