//! Logical-pixel geometry primitives.
//!
//! All coordinates are expressed in logical pixels with the origin in the
//! top-left corner. Physical pixel conversion is the renderer's job.

/// A position in logical pixels.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Point {
    /// Distance from the left edge.
    pub x: f32,
    /// Distance from the top edge.
    pub y: f32,
}

impl Point {
    /// Creates a point.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Returns whether both coordinates are finite.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// A two-dimensional extent in logical pixels.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Size {
    /// Horizontal extent.
    pub width: f32,
    /// Vertical extent.
    pub height: f32,
}

impl Size {
    /// A zero-sized extent.
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Creates a size.
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    /// Returns whether both extents are finite and non-negative.
    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width >= 0.0 && self.height >= 0.0
    }

    /// Returns whether either extent is zero.
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// An axis-aligned rectangle described by its origin and size.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Position of the top-left corner.
    pub origin: Point,
    /// Extent of the rectangle.
    pub size: Size,
}

impl Rect {
    /// Creates a rectangle from an origin and a size.
    pub const fn new(origin: Point, size: Size) -> Self {
        Self { origin, size }
    }

    /// Creates a rectangle at `(0, 0)`.
    pub const fn from_size(size: Size) -> Self {
        Self {
            origin: Point::new(0.0, 0.0),
            size,
        }
    }

    /// Returns the right edge coordinate.
    pub fn right(self) -> f32 {
        self.origin.x + self.size.width
    }

    /// Returns the bottom edge coordinate.
    pub fn bottom(self) -> f32 {
        self.origin.y + self.size.height
    }

    /// Returns whether the point lies inside the rectangle, excluding its
    /// right and bottom edges.
    pub fn contains(self, point: Point) -> bool {
        point.x >= self.origin.x
            && point.x < self.right()
            && point.y >= self.origin.y
            && point.y < self.bottom()
    }

    /// Returns the overlapping region of two rectangles, or `None` when they
    /// do not overlap. Touching edges do not count as an overlap.
    pub fn intersect(self, other: Self) -> Option<Self> {
        let x0 = self.origin.x.max(other.origin.x);
        let y0 = self.origin.y.max(other.origin.y);
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        Some(Self::new(Point::new(x0, y0), Size::new(x1 - x0, y1 - y0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_contains_only_interior() {
        let rect = Rect::new(Point::new(10.0, 20.0), Size::new(30.0, 40.0));
        assert!(rect.contains(Point::new(10.0, 20.0)));
        assert!(rect.contains(Point::new(39.9, 59.9)));
        assert!(!rect.contains(Point::new(40.0, 59.9)));
        assert!(!rect.contains(Point::new(9.9, 20.0)));
    }

    #[test]
    fn intersect_returns_overlap() {
        let a = Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 10.0));
        let b = Rect::new(Point::new(5.0, 5.0), Size::new(10.0, 10.0));
        assert_eq!(
            a.intersect(b),
            Some(Rect::new(Point::new(5.0, 5.0), Size::new(5.0, 5.0)))
        );
        assert_eq!(
            a.intersect(Rect::new(Point::new(10.0, 0.0), Size::new(5.0, 5.0))),
            None
        );
    }

    #[test]
    fn size_validation() {
        assert!(Size::new(10.0, 10.0).is_valid());
        assert!(!Size::new(-1.0, 10.0).is_valid());
        assert!(!Size::new(f32::NAN, 10.0).is_valid());
        assert!(Size::ZERO.is_empty());
    }
}
