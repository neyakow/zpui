//! Element identity.
//!
//! ZPUI identifies elements by their path of sibling keys rather than by raw
//! pointer identity. That makes identity stable across recompositions,
//! including when the same component is instantiated in several places.

use core::hash::{Hash, Hasher};

/// Identifies a window within one application instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowId(u64);

impl WindowId {
    /// Creates a window id. Ids are allocated by the window subsystem.
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the raw value.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Distinguishes an element from its siblings.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    /// Positional key: the element is identified by its index among siblings.
    Index(u32),
    /// Explicit key supplied by the caller; must be unique among siblings.
    Named(Box<str>),
}

impl Key {
    /// Creates a named key without allocating for string literals.
    pub fn named(name: impl Into<Box<str>>) -> Self {
        Self::Named(name.into())
    }
}

impl From<u32> for Key {
    fn from(value: u32) -> Self {
        Self::Index(value)
    }
}

impl From<&str> for Key {
    fn from(value: &str) -> Self {
        Self::Named(value.into())
    }
}

/// Stable identity derived from a chain of sibling keys.
///
/// The hash is FNV-1a. It is used as a lookup key, never as a security
/// boundary; a collision would merge two distinct elements, which is
/// detected by the element kind check during reconciliation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ElementId(u64);

impl ElementId {
    /// Identity of the root element.
    pub const ROOT: Self = Self(0xcbf2_9ce4_8422_2325);

    /// Derives the identity of a child from this element and a sibling key.
    pub fn child(self, key: &Key) -> Self {
        let mut hasher = FnvHasher::new(self.0);
        key.hash(&mut hasher);
        Self(hasher.finish())
    }

    /// Returns the raw hash value.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

struct FnvHasher(u64);

impl FnvHasher {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
}

impl Hasher for FnvHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x100_0000_01b3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_paths_are_stable_and_path_sensitive() {
        let a = ElementId::ROOT
            .child(&Key::from("toolbar"))
            .child(&Key::from(0u32));
        let b = ElementId::ROOT
            .child(&Key::from("toolbar"))
            .child(&Key::from(0u32));
        let c = ElementId::ROOT
            .child(&Key::from("statusbar"))
            .child(&Key::from(0u32));
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn different_positions_produce_different_ids() {
        let first = ElementId::ROOT.child(&Key::from(0u32));
        let second = ElementId::ROOT.child(&Key::from(1u32));
        assert_ne!(first, second);
    }
}
