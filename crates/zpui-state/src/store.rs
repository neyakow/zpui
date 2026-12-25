//! Store implementation: typed values, subscriptions, batching and draining.

use core::any::Any;
use core::mem;
use std::collections::VecDeque;
use std::rc::Rc;

use zpui_core::id::ElementId;
use zpui_core::invalidation::Invalidation;

use crate::types::{ChangeEvent, State, StateId, Subscription, SubscriptionId, SubscriptionOwner};

type ChangeCallback = dyn FnMut(&mut StateStore, &ChangeEvent);
type EqualityFn = Box<dyn Fn(&dyn Any, &dyn Any) -> bool>;

struct StateMeta {
    impact: Invalidation,
    generation: u64,
    equal: EqualityFn,
}

impl StateMeta {
    fn changed(&self, old: &dyn Any, new: &dyn Any) -> bool {
        !(self.equal)(old, new)
    }
}

struct Subscriber {
    id: SubscriptionId,
    state: StateId,
    owner: SubscriptionOwner,
    callback: Option<Box<ChangeCallback>>,
    active: bool,
}

/// Owner of typed state values and their subscriptions.
///
/// All operations require `&mut StateStore`; a store is not `Sync`. Dropping
/// the store makes every [`Subscription`] issued by it inactive without any
/// callback from the store to the token.
pub struct StateStore {
    liveness: Rc<()>,
    values: Vec<Box<dyn Any>>,
    meta: Vec<StateMeta>,
    subscribers: Vec<Subscriber>,
    next_subscriber: u64,
    batch_depth: usize,
    notifying: bool,
    pending_events: VecDeque<ChangeEvent>,
    pending_invalidation: Invalidation,
    pending_unsubscribes: Vec<SubscriptionId>,
    pending_live_owners: Option<Vec<(ElementId, u64)>>,
    pending_clear: bool,
    notification_limit: usize,
}

impl Default for StateStore {
    fn default() -> Self {
        Self::new()
    }
}

impl StateStore {
    /// Creates an empty store.
    pub fn new() -> Self {
        Self {
            liveness: Rc::new(()),
            values: Vec::new(),
            meta: Vec::new(),
            subscribers: Vec::new(),
            next_subscriber: 0,
            batch_depth: 0,
            notifying: false,
            pending_events: VecDeque::new(),
            pending_invalidation: Invalidation::EMPTY,
            pending_unsubscribes: Vec::new(),
            pending_live_owners: None,
            pending_clear: false,
            notification_limit: 256,
        }
    }

    /// Creates a state that notifies on every committed write.
    pub fn create<T: 'static>(&mut self, value: T, impact: Invalidation) -> State<T> {
        self.insert(value, impact, Box::new(|_, _| false))
    }

    /// Creates a state that notifies only when `PartialEq` reports a change.
    pub fn create_tracked<T: PartialEq + 'static>(
        &mut self,
        value: T,
        impact: Invalidation,
    ) -> State<T> {
        self.insert(
            value,
            impact,
            Box::new(|old, new| {
                let old = old.downcast_ref::<T>().expect("state type is stable");
                let new = new.downcast_ref::<T>().expect("state type is stable");
                old == new
            }),
        )
    }

    fn insert<T: 'static>(
        &mut self,
        value: T,
        impact: Invalidation,
        equal: EqualityFn,
    ) -> State<T> {
        let id = StateId(self.values.len() as u64);
        self.values.push(Box::new(value));
        self.meta.push(StateMeta {
            impact,
            generation: 0,
            equal,
        });
        State::new(id)
    }

    /// Borrows a value, if the handle belongs to this store and has type `T`.
    pub fn read<T: 'static>(&self, state: State<T>) -> Option<&T> {
        self.values.get(state.id.0 as usize)?.downcast_ref::<T>()
    }

    /// Replaces a value and records a change according to its detection rule.
    pub fn set<T: 'static>(&mut self, state: State<T>, value: T) {
        let index = state.id.0 as usize;
        let old = mem::replace(&mut self.values[index], Box::new(value));
        let changed = self.meta[index].changed(old.as_ref(), self.values[index].as_ref());
        self.record(state.id, changed);
    }

    /// Replaces a value computed from the current one.
    ///
    /// The closure borrows the current value immutably and returns the new
    /// value, so neither `Clone` nor mutable aliasing is required.
    pub fn update<T: 'static>(&mut self, state: State<T>, change: impl FnOnce(&T) -> T) {
        let index = state.id.0 as usize;
        let new = change(
            self.values[index]
                .downcast_ref::<T>()
                .expect("state handle is typed"),
        );
        let changed = self.meta[index].changed(self.values[index].as_ref(), &new);
        self.values[index] = Box::new(new);
        self.record(state.id, changed);
    }

    /// Returns the invalidation declared for a state.
    pub fn impact(&self, state: StateId) -> Option<Invalidation> {
        self.meta.get(state.0 as usize).map(|meta| meta.impact)
    }

    /// Returns how many changes a state has committed.
    pub fn change_count(&self, state: StateId) -> u64 {
        self.meta
            .get(state.0 as usize)
            .map_or(0, |meta| meta.generation)
    }

    /// Returns the number of values in the store.
    pub fn state_count(&self) -> usize {
        self.values.len()
    }

    /// Returns the number of live subscriptions.
    pub fn subscription_count(&self) -> usize {
        self.subscribers.iter().filter(|entry| entry.active).count()
    }

    /// Subscribes to changes of one state.
    ///
    /// Callbacks run in subscription order and may mutate the store; such
    /// mutations produce events that are drained after the current event,
    /// subject to [`Self::set_notification_limit`].
    pub fn subscribe<T, F>(
        &mut self,
        state: State<T>,
        owner: SubscriptionOwner,
        callback: F,
    ) -> Subscription
    where
        T: 'static,
        F: FnMut(&mut StateStore, &ChangeEvent) + 'static,
    {
        let id = SubscriptionId(self.next_subscriber);
        self.next_subscriber += 1;
        self.subscribers.push(Subscriber {
            id,
            state: state.id,
            owner,
            callback: Some(Box::new(callback)),
            active: true,
        });
        Subscription {
            id,
            liveness: Rc::downgrade(&self.liveness),
        }
    }

    /// Unsubscribes a live token. Idempotent on stale tokens.
    pub fn unsubscribe(&mut self, subscription: Subscription) -> bool {
        if !self.valid_token(&subscription) {
            return false;
        }
        if self.notifying {
            self.pending_unsubscribes.push(subscription.id);
            return true;
        }
        self.remove_subscriber(subscription.id)
    }

    /// Removes all subscriptions, regardless of owner.
    pub fn clear_subscriptions(&mut self) {
        self.pending_clear = true;
        if !self.notifying {
            self.subscribers.clear();
            self.pending_unsubscribes.clear();
            self.pending_clear = false;
        }
    }

    /// Drops element subscriptions whose `(ElementId, instance)` is not live.
    ///
    /// Global subscriptions are retained. This is how element-scoped
    /// subscriptions are tied to the element tree: the runtime supplies the
    /// live element identity/instance pairs. Calls during notification take
    /// effect at the next drain.
    pub fn retain_element_owners(&mut self, live: &[(ElementId, u64)]) {
        if self.notifying {
            self.pending_live_owners = Some(live.to_vec());
            return;
        }
        self.subscribers
            .retain(|entry| Self::owner_is_live(entry.owner, live));
    }

    /// Returns whether a subscription token still names a live subscription.
    pub fn is_subscription_active(&self, subscription: &Subscription) -> bool {
        self.valid_token(subscription)
            && !self.pending_clear
            && self
                .subscribers
                .iter()
                .any(|entry| entry.id == subscription.id && entry.active)
    }

    fn valid_token(&self, subscription: &Subscription) -> bool {
        subscription
            .liveness
            .upgrade()
            .is_some_and(|marker| Rc::ptr_eq(&marker, &self.liveness))
            && !self.pending_unsubscribes.contains(&subscription.id)
    }

    fn remove_subscriber(&mut self, id: SubscriptionId) -> bool {
        let before = self.subscribers.len();
        self.subscribers.retain(|entry| entry.id != id);
        before != self.subscribers.len()
    }

    /// Groups writes into one notification flush. Nested batches are
    /// supported; only the outermost batch flushes.
    pub fn batch<R>(&mut self, changes: impl FnOnce(&mut Self) -> R) -> R {
        self.batch_depth += 1;
        let result = changes(self);
        self.batch_depth -= 1;
        if self.batch_depth == 0 {
            self.flush();
        }
        result
    }

    /// Sets the maximum number of change events drained per flush.
    pub fn set_notification_limit(&mut self, limit: usize) {
        self.notification_limit = limit.max(1);
    }

    /// Drains queued notifications in change order.
    ///
    /// Invalidation from drained changes remains pending until
    /// [`Self::take_pending_invalidation`] consumes it.
    pub fn flush(&mut self) {
        if self.notifying || self.batch_depth > 0 {
            return;
        }
        self.notifying = true;
        let mut subscribers = mem::take(&mut self.subscribers);
        let mut queue = mem::take(&mut self.pending_events);
        let mut processed = 0;
        while let Some(event) = queue.pop_front() {
            subscribers.append(&mut self.subscribers);
            self.apply_pending_ownership(&mut subscribers);
            let count = subscribers.len();
            for subscriber in subscribers.iter_mut().take(count) {
                if !subscriber.active || subscriber.state != event.state {
                    continue;
                }
                let mut callback = subscriber
                    .callback
                    .take()
                    .expect("subscriber callback is restored after each call");
                callback(self, &event);
                subscriber.callback = Some(callback);
            }
            queue.extend(mem::take(&mut self.pending_events));
            processed += 1;
            if processed >= self.notification_limit {
                break;
            }
        }
        subscribers.append(&mut self.subscribers);
        self.apply_pending_ownership(&mut subscribers);
        self.subscribers = subscribers;
        self.pending_events = queue;
        self.notifying = false;
    }

    fn apply_pending_ownership(&mut self, subscribers: &mut Vec<Subscriber>) {
        if let Some(live) = self.pending_live_owners.as_deref() {
            subscribers.retain(|entry| Self::owner_is_live(entry.owner, live));
            self.pending_live_owners = None;
        }
        if self.pending_clear {
            subscribers.clear();
            self.pending_clear = false;
        }
        if !self.pending_unsubscribes.is_empty() {
            subscribers.retain(|entry| !self.pending_unsubscribes.contains(&entry.id));
            self.pending_unsubscribes.clear();
        }
    }

    fn owner_is_live(owner: SubscriptionOwner, live: &[(ElementId, u64)]) -> bool {
        match owner {
            SubscriptionOwner::Global => true,
            SubscriptionOwner::Element { id, instance } => live
                .iter()
                .any(|&(live_id, live_instance)| live_id == id && live_instance == instance),
        }
    }

    fn record(&mut self, id: StateId, changed: bool) {
        if !changed {
            return;
        }
        let meta = &mut self.meta[id.0 as usize];
        meta.generation += 1;
        let event = ChangeEvent {
            state: id,
            impact: meta.impact,
            generation: meta.generation,
        };
        // Inside a batch or a notification drain, repeated changes to the
        // same state coalesce into one queued event with the latest
        // generation and the union of invalidation flags.
        if (self.batch_depth > 0 || self.notifying)
            && let Some(existing) = self
                .pending_events
                .iter_mut()
                .find(|pending| pending.state == id)
        {
            existing.generation = event.generation;
            existing.impact.insert(event.impact);
        } else {
            self.pending_events.push_back(event);
        }
        self.pending_invalidation.insert(event.impact);
        self.flush();
    }

    /// Returns invalidation accumulated by changes since the last take.
    pub fn pending_invalidation(&self) -> Invalidation {
        self.pending_invalidation
    }

    /// Takes and clears accumulated invalidation.
    pub fn take_pending_invalidation(&mut self) -> Invalidation {
        mem::replace(&mut self.pending_invalidation, Invalidation::EMPTY)
    }
}
