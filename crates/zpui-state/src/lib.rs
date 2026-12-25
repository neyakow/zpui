//! Typed application state for ZPUI.
//!
//! [`StateStore`] owns all values and subscriptions. [`State<T>`] is a small
//! typed handle, not a shared cell: every read and write goes through the
//! owning store, so there is no global mutable state, no `Arc<Mutex<_>>` and
//! no reference cycle between a store and its callbacks.
//!
//! Values are never required to implement `Clone`. Callers that want
//! equality-based change detection create a state with
//! [`StateStore::create_tracked`], which requires only `PartialEq`.
//!
//! The store is deliberately **single-threaded** (`!Sync`); cross-thread
//! notification can later be added as a separate adapter.

mod store;
mod types;

pub use store::StateStore;
pub use types::{ChangeEvent, State, StateId, Subscription, SubscriptionId, SubscriptionOwner};
