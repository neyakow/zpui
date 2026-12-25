//! Per-element widget state storage.

use core::any::{Any, TypeId};
use core::fmt;
use std::collections::HashMap;

/// Typed state slots owned by one retained element.
///
/// State lives on the element node, not in a global map and not inside the
/// immutable spec. It survives reconciliation as long as the element keeps its
/// identity (same kind and sibling key). The runtime is single-threaded, so
/// slots need only `Send`, not `Sync`.
#[derive(Default)]
pub struct StateSlots {
    slots: HashMap<TypeId, Box<dyn Any + Send>>,
}

impl StateSlots {
    /// Creates an empty state container.
    pub fn new() -> Self {
        Self::default()
    }

    /// Borrows state of type `T`, if present.
    pub fn get<T: Any + Send>(&self) -> Option<&T> {
        self.slots
            .get(&TypeId::of::<T>())
            .and_then(|slot| slot.downcast_ref::<T>())
    }

    /// Mutably borrows state of type `T`, if present.
    pub fn get_mut<T: Any + Send>(&mut self) -> Option<&mut T> {
        self.slots
            .get_mut(&TypeId::of::<T>())
            .and_then(|slot| slot.downcast_mut::<T>())
    }

    /// Borrows state of type `T`, creating it with `init` when absent.
    pub fn get_or_init<T, F>(&mut self, init: F) -> &mut T
    where
        T: Any + Send,
        F: FnOnce() -> T,
    {
        self.slots
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(init()))
            .downcast_mut::<T>()
            .expect("state slot type is derived from its key")
    }

    /// Removes and returns the boxed state of type `T`.
    pub fn remove<T: Any + Send>(&mut self) -> Option<Box<dyn Any + Send>> {
        self.slots.remove(&TypeId::of::<T>())
    }

    /// Returns the number of occupied slots.
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Returns whether no slots are occupied.
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}

impl fmt::Debug for StateSlots {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StateSlots")
            .field("len", &self.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(PartialEq, Debug)]
    struct Counter(u32);

    #[test]
    fn state_is_created_once_and_typed() {
        let mut slots = StateSlots::new();
        assert_eq!(slots.get::<Counter>(), None);
        slots.get_or_init(|| Counter(0));
        slots.get_mut::<Counter>().unwrap().0 += 1;
        assert_eq!(slots.get::<Counter>(), Some(&Counter(1)));
        assert_eq!(slots.len(), 1);
        assert!(slots.remove::<Counter>().is_some());
        assert!(slots.is_empty());
    }
}
