//! Public handles and event descriptors.

use core::fmt;
use core::marker::PhantomData;
use std::rc::Weak;

use zpui_core::id::ElementId;
use zpui_core::invalidation::Invalidation;

use crate::store::StateStore;

/// Identifies one typed value inside a [`StateStore`](crate::StateStore).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StateId(pub(crate) u64);

impl StateId {
    /// Returns the raw store-local index.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Typed handle to a value owned by a store.
///
/// The handle contains no reference to the store and does not clone the
/// value. It is only meaningful with the store that created it.
pub struct State<T> {
    pub(crate) id: StateId,
    marker: PhantomData<fn() -> T>,
}

impl<T> State<T> {
    pub(crate) fn new(id: StateId) -> Self {
        Self {
            id,
            marker: PhantomData,
        }
    }

    /// Returns the untyped state id.
    pub const fn id(self) -> StateId {
        self.id
    }
}

impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for State<T> {}

impl<T> fmt::Debug for State<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("State").field(&self.id).finish()
    }
}

/// Identifies a subscription inside a store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SubscriptionId(pub(crate) u64);

/// Describes one committed state change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangeEvent {
    /// State that changed.
    pub state: StateId,
    /// Invalidation declared for that state.
    pub impact: Invalidation,
    /// New change generation, starting at one for the first change.
    pub generation: u64,
}

/// Entity that owns a subscription's lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubscriptionOwner {
    /// Lives until explicitly unsubscribed or the store is dropped.
    Global,
    /// Lives while this element instance exists.
    Element {
        /// Stable element identity.
        id: ElementId,
        /// Instance token that changes when the element is replaced.
        instance: u64,
    },
}

impl SubscriptionOwner {
    /// Creates an element-scoped owner.
    pub const fn element(id: ElementId, instance: u64) -> Self {
        Self::Element { id, instance }
    }
}

/// Ownership token for one subscription.
///
/// The token holds a weak liveness marker: when the owning store is dropped,
/// every token issued by it becomes inactive automatically.
pub struct Subscription {
    pub(crate) id: SubscriptionId,
    pub(crate) liveness: Weak<()>,
}

impl Subscription {
    /// Returns whether the subscription is still live in `store`.
    pub fn is_active(&self, store: &StateStore) -> bool {
        store.is_subscription_active(self)
    }

    /// Unsubscribes and consumes the token.
    pub fn unsubscribe(self, store: &mut StateStore) -> bool {
        store.unsubscribe(self)
    }
}

impl Clone for Subscription {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            liveness: self.liveness.clone(),
        }
    }
}

impl fmt::Debug for Subscription {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Subscription")
            .field("id", &self.id)
            .field("live", &self.liveness.upgrade().is_some())
            .finish()
    }
}
