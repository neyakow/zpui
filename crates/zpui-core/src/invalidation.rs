//! Typed frame-invalidation vocabulary.
//!
//! This type lives in the leaf crate so state, widgets and the runtime can
//! all speak the same language without depending on each other. The runtime
//! re-exports it as `zpui_runtime::Invalidation`.

use core::ops::{BitOr, BitOrAssign};

/// Typed work requested for a future frame.
///
/// Flags are bits so independent sources can invalidate without overwriting
/// each other. [`Self::normalized`] expands the dependency rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Invalidation(u8);

impl Invalidation {
    /// No pending work.
    pub const EMPTY: Self = Self(0);
    /// Queued input awaits delivery. Managed by the scheduler.
    pub const NEEDS_INPUT: Self = Self(1);
    /// The element description changed.
    pub const NEEDS_COMPOSE: Self = Self(2);
    /// Computed layout is stale.
    pub const NEEDS_LAYOUT: Self = Self(4);
    /// Visual output needs regeneration.
    pub const NEEDS_PAINT: Self = Self(8);
    /// Animation state needs advancing.
    pub const NEEDS_ANIMATION: Self = Self(16);

    /// Returns whether all bits of `other` are present.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Returns the union of two flag sets.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Adds flags to this set.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Removes flags from this set.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    /// Returns whether no work is pending.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Expands implied work: compose implies layout and paint, layout and
    /// animation imply paint. Input itself never implies visual work.
    pub fn normalized(self) -> Self {
        let mut result = self;
        if result.contains(Self::NEEDS_COMPOSE) {
            result.insert(Self::NEEDS_LAYOUT);
        }
        if result.contains(Self::NEEDS_LAYOUT) || result.contains(Self::NEEDS_ANIMATION) {
            result.insert(Self::NEEDS_PAINT);
        }
        result
    }
}

impl BitOr for Invalidation {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

impl BitOrAssign for Invalidation {
    fn bitor_assign(&mut self, rhs: Self) {
        self.insert(rhs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dependency_rules_apply() {
        let compose = Invalidation::NEEDS_COMPOSE.normalized();
        assert!(compose.contains(Invalidation::NEEDS_LAYOUT));
        assert!(compose.contains(Invalidation::NEEDS_PAINT));
        assert_eq!(
            Invalidation::NEEDS_LAYOUT.normalized(),
            Invalidation::NEEDS_LAYOUT | Invalidation::NEEDS_PAINT
        );
        assert_eq!(
            Invalidation::NEEDS_ANIMATION.normalized(),
            Invalidation::NEEDS_ANIMATION | Invalidation::NEEDS_PAINT
        );
        assert_eq!(
            Invalidation::NEEDS_INPUT.normalized(),
            Invalidation::NEEDS_INPUT
        );
        assert_eq!(
            Invalidation::NEEDS_PAINT.normalized(),
            Invalidation::NEEDS_PAINT
        );
    }

    /// Normalization must be idempotent, additive and must never invent
    /// composition or input work from visual/animation flags.
    #[test]
    fn normalization_property() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        for _ in 0..512 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let raw = Invalidation((seed & 0x1f) as u8);
            let normalized = raw.normalized();
            assert!(normalized.contains(raw));
            assert_eq!(normalized, normalized.normalized());
            assert!(
                !normalized.contains(Invalidation::NEEDS_COMPOSE)
                    || raw.contains(Invalidation::NEEDS_COMPOSE)
            );
            assert!(
                !normalized.contains(Invalidation::NEEDS_INPUT)
                    || raw.contains(Invalidation::NEEDS_INPUT)
            );
            if normalized.contains(Invalidation::NEEDS_LAYOUT)
                || normalized.contains(Invalidation::NEEDS_ANIMATION)
                || normalized.contains(Invalidation::NEEDS_COMPOSE)
            {
                assert!(normalized.contains(Invalidation::NEEDS_PAINT));
            }
        }
    }
}
