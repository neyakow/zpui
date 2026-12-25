# ADR-0017: Subscription tokens and explicit ownership lifetimes

- Status: Accepted
- Date: 2026-12-25

## Context

Callbacks that outlive their consumer cause use-after-free style bugs in
managed UI frameworks. A subscription design based on strong references from
store to consumer (or consumer to store) easily creates reference cycles and
uncontrolled callback recursion.

## Decision

- `Subscription` is a token containing a subscription id and a `Weak<()>`
  liveness marker. The store holds the matching `Rc<()>`; dropping the store
  instantly invalidates all its tokens without invoking any callback.
- `Subscription::unsubscribe(self, &mut StateStore)` consumes the token, so
  ownership can only be released once. `StateStore::clear_subscriptions`
  removes all subscriptions at once.
- `SubscriptionOwner` is either `Global` or `Element { id, instance }`.
  Element owners use the same instance tokens as focus management.
  `StateStore::retain_element_owners` drops subscriptions whose element slot
  was removed or replaced; `FrameScheduler::run_frame_with_state` calls it
  each frame with the current tree's live owners.
- Callbacks are `FnMut(&mut StateStore, &ChangeEvent)`, invoked in insertion
  order. The store never holds a strong reference to a consumer; user
  callbacks may hold their own state, which must not capture the store token
  cycle.
- New subscriptions created during notification do not receive the event that
  created them; they can receive subsequent events in the same drain.

## Consequences

- No callbacks reach destroyed stores or stale element instances.
- Cleanup is deterministic and does not rely on `Drop` running callbacks.
- Element-scoped pruning happens at frame start, so a subscription to an
  element removed during that same frame is pruned by the following frame.
- Users must explicitly unsubscribe global subscriptions when their consumer
  dies; tokens cannot do it automatically without shared ownership.
