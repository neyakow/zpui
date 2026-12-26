//! Coordinate and viewport semantics.
//!
//! Logical coordinates use `f32`, have their origin in the top-left corner,
//! grow right/down and are measured in logical pixels. Physical coordinates
//! are integer pixels derived by multiplying logical values by the viewport's
//! device scale factor. Clipping happens in physical pixels after conversion.

use zpui_core::geometry::{Rect, Size};

/// Integer pixel dimensions of a render target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PhysicalSize {
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
}

impl PhysicalSize {
    /// A zero-sized target.
    pub const ZERO: Self = Self {
        width: 0,
        height: 0,
    };

    /// Creates a physical size.
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Returns whether either dimension is zero.
    pub fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

/// Axis-aligned rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalRect {
    /// Left edge in physical pixels.
    pub x: u32,
    /// Top edge in physical pixels.
    pub y: u32,
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
}

impl PhysicalRect {
    /// Intersects two physical rectangles, or returns `None` when disjoint.
    pub fn intersect(self, other: Self) -> Option<Self> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = (self.x + self.width).min(other.x + other.width);
        let y1 = (self.y + self.height).min(other.y + other.height);
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        Some(Self {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
        })
    }

    /// Returns whether the rectangle has no pixels.
    pub fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

/// Logical viewport plus device scale factor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    /// Logical size in ZPUI units.
    pub logical_size: Size,
    /// Device scale factor; one logical pixel equals this many physical pixels.
    pub scale_factor: f32,
}

impl Viewport {
    /// Creates a viewport, rejecting non-positive or non-finite scale factors.
    pub fn new(logical_size: Size, scale_factor: f32) -> Option<Self> {
        if !scale_factor.is_finite() || scale_factor <= 0.0 || !logical_size.is_valid() {
            return None;
        }
        Some(Self {
            logical_size,
            scale_factor,
        })
    }

    /// Rounds the logical size up to whole physical pixels.
    pub fn physical_size(self) -> PhysicalSize {
        PhysicalSize::new(
            (self.logical_size.width * self.scale_factor).ceil() as u32,
            (self.logical_size.height * self.scale_factor).ceil() as u32,
        )
    }
}

/// Converts a logical rectangle to physical pixels, clipped to the viewport.
///
/// Edges are rounded to the nearest physical pixel. Rectangles that fall
/// completely outside the viewport, have non-finite coordinates or have
/// non-positive size return `None`.
pub fn to_physical_rect(rect: Rect, viewport: Viewport) -> Option<PhysicalRect> {
    if !rect.size.is_valid() || !rect.origin.is_finite() || rect.size.is_empty() {
        return None;
    }
    let scale = viewport.scale_factor;
    let physical = viewport.physical_size();
    let x0 = (rect.origin.x * scale).round().max(0.0);
    let y0 = (rect.origin.y * scale).round().max(0.0);
    let x1 = ((rect.origin.x + rect.size.width) * scale)
        .round()
        .min(physical.width as f32);
    let y1 = ((rect.origin.y + rect.size.height) * scale)
        .round()
        .min(physical.height as f32);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some(PhysicalRect {
        x: x0 as u32,
        y: y0 as u32,
        width: (x1 - x0) as u32,
        height: (y1 - y0) as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zpui_core::geometry::Point;

    fn viewport(scale: f32) -> Viewport {
        Viewport::new(Size::new(10.0, 10.0), scale).unwrap()
    }

    #[test]
    fn viewport_rejects_bad_scale() {
        assert!(Viewport::new(Size::new(10.0, 10.0), 0.0).is_none());
        assert!(Viewport::new(Size::new(10.0, 10.0), f32::NAN).is_none());
        assert_eq!(viewport(2.0).physical_size(), PhysicalSize::new(20, 20));
    }

    #[test]
    fn logical_to_physical_uses_scale_and_clips() {
        let rect = Rect::new(Point::new(1.0, 2.0), Size::new(3.0, 4.0));
        assert_eq!(
            to_physical_rect(rect, viewport(2.0)),
            Some(PhysicalRect {
                x: 2,
                y: 4,
                width: 6,
                height: 8
            })
        );
        let outside = Rect::new(Point::new(8.0, 8.0), Size::new(5.0, 5.0));
        assert_eq!(
            to_physical_rect(outside, viewport(1.0)),
            Some(PhysicalRect {
                x: 8,
                y: 8,
                width: 2,
                height: 2
            })
        );
        assert_eq!(
            to_physical_rect(
                Rect::new(Point::new(20.0, 0.0), Size::new(5.0, 5.0)),
                viewport(1.0)
            ),
            None
        );
    }

    #[test]
    fn physical_rect_intersection() {
        let a = PhysicalRect {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        };
        let b = PhysicalRect {
            x: 5,
            y: 5,
            width: 10,
            height: 10,
        };
        assert_eq!(
            a.intersect(b),
            Some(PhysicalRect {
                x: 5,
                y: 5,
                width: 5,
                height: 5
            })
        );
    }
}
