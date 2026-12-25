//! Typed state store behavior tests.

use std::cell::RefCell;
use std::rc::Rc;

use zpui_core::id::ElementId;
use zpui_core::invalidation::Invalidation;
use zpui_state::{StateStore, SubscriptionOwner};

#[derive(Debug, PartialEq)]
struct NoClone(u32);

#[test]
fn typed_read_write_and_independent_stores() {
    let mut first = StateStore::new();
    let mut second = StateStore::new();
    let value = first.create_tracked(1u32, Invalidation::NEEDS_PAINT);
    let other = second.create_tracked(1u32, Invalidation::NEEDS_PAINT);

    first.set(value, 7);
    assert_eq!(first.read(value), Some(&7));
    assert_eq!(second.read(other), Some(&1));
    let wrong_type = second.create(9u8, Invalidation::EMPTY);
    assert_eq!(second.read(wrong_type), Some(&9));

    first.update(value, |current| current + 1);
    assert_eq!(first.read(value), Some(&8));

    let non_clone = first.create(NoClone(3), Invalidation::EMPTY);
    assert_eq!(first.read(non_clone), Some(&NoClone(3)));
    first.set(non_clone, NoClone(4));
    assert_eq!(first.read(non_clone), Some(&NoClone(4)));
}

#[test]
fn equality_detection_avoids_redundant_notifications() {
    let mut store = StateStore::new();
    let tracked = store.create_tracked(5u32, Invalidation::NEEDS_PAINT);
    let always = store.create(1u32, Invalidation::NEEDS_COMPOSE);
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&log);
    store.subscribe(tracked, SubscriptionOwner::Global, move |_, event| {
        sink.borrow_mut().push(event.generation)
    });

    store.set(tracked, 5);
    assert!(log.borrow().is_empty());
    assert_eq!(store.change_count(tracked.id()), 0);

    store.set(tracked, 6);
    store.set(tracked, 6);
    assert_eq!(*log.borrow(), vec![1]);

    let sink = Rc::clone(&log);
    store.subscribe(always, SubscriptionOwner::Global, move |_, event| {
        sink.borrow_mut().push(event.generation + 100)
    });
    store.set(always, 1);
    assert_eq!(log.borrow().len(), 2);
    assert_eq!(store.impact(tracked.id()), Some(Invalidation::NEEDS_PAINT));
}

#[test]
fn subscribers_can_unsubscribe_and_be_cleared() {
    let mut store = StateStore::new();
    let value = store.create(0u32, Invalidation::NEEDS_PAINT);
    let first_log = Rc::new(RefCell::new(0));
    let second_log = Rc::new(RefCell::new(0));
    let first_sink = Rc::clone(&first_log);
    let first = store.subscribe(value, SubscriptionOwner::Global, move |_, _| {
        *first_sink.borrow_mut() += 1
    });
    let second_sink = Rc::clone(&second_log);
    let second = store.subscribe(value, SubscriptionOwner::Global, move |_, _| {
        *second_sink.borrow_mut() += 1
    });

    store.set(value, 1);
    assert_eq!((*first_log.borrow(), *second_log.borrow()), (1, 1));
    assert!(first.clone().unsubscribe(&mut store));
    assert!(!first.unsubscribe(&mut store));
    store.set(value, 2);
    assert_eq!((*first_log.borrow(), *second_log.borrow()), (1, 2));
    assert!(second.is_active(&store));

    store.clear_subscriptions();
    store.set(value, 3);
    assert_eq!(*second_log.borrow(), 2);
    assert_eq!(store.subscription_count(), 0);
}

#[test]
fn dropping_store_invalidates_tokens_without_callbacks() {
    let subscription = {
        let mut store = StateStore::new();
        let value = store.create(0u32, Invalidation::NEEDS_PAINT);
        store.subscribe(value, SubscriptionOwner::Global, |_, _| {})
    };
    let mut other = StateStore::new();
    assert!(!subscription.is_active(&other));
    assert!(!subscription.unsubscribe(&mut other));
}

#[test]
fn nested_batches_coalesce_notifications_and_invalidation() {
    let mut store = StateStore::new();
    let a = store.create(0u32, Invalidation::NEEDS_PAINT);
    let b = store.create_tracked(0u32, Invalidation::NEEDS_LAYOUT);
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&log);
    store.subscribe(a, SubscriptionOwner::Global, move |_, event| {
        sink.borrow_mut().push(("a", event.state, event.generation))
    });
    let sink = Rc::clone(&log);
    store.subscribe(b, SubscriptionOwner::Global, move |_, event| {
        sink.borrow_mut().push(("b", event.state, event.generation))
    });

    store.batch(|store| {
        store.set(a, 1);
        store.set(a, 2);
        store.batch(|store| {
            store.set(a, 3);
            store.set(b, 4);
        });
        assert!(log.borrow().is_empty());
    });

    let entries = log.borrow();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].0, "a");
    assert_eq!(entries[0].2, 3);
    assert_eq!(entries[1].0, "b");
    assert_eq!(
        store.pending_invalidation(),
        Invalidation::NEEDS_PAINT | Invalidation::NEEDS_LAYOUT
    );
    assert_eq!(store.change_count(a.id()), 3);
}

#[test]
fn mutations_during_notification_are_driven_after_current_event() {
    let mut store = StateStore::new();
    let a = store.create(0u32, Invalidation::NEEDS_PAINT);
    let b = store.create(0u32, Invalidation::NEEDS_PAINT);
    let log = Rc::new(RefCell::new(Vec::new()));

    let sink = Rc::clone(&log);
    store.subscribe(a, SubscriptionOwner::Global, move |store, _| {
        sink.borrow_mut().push("a");
        store.set(b, 1);
    });
    let sink = Rc::clone(&log);
    store.subscribe(b, SubscriptionOwner::Global, move |_, _| {
        sink.borrow_mut().push("b");
    });

    store.set(a, 1);
    assert_eq!(*log.borrow(), vec!["a", "b"]);
}

#[test]
fn notification_limit_bounds_recursive_mutations() {
    let mut store = StateStore::new();
    store.set_notification_limit(3);
    let value = store.create(0u32, Invalidation::NEEDS_PAINT);
    let calls = Rc::new(RefCell::new(0));
    let sink = Rc::clone(&calls);
    let handle = value;
    store.subscribe(value, SubscriptionOwner::Global, move |store, event| {
        *sink.borrow_mut() += 1;
        if event.generation < 10 {
            store.set(handle, 1);
        }
    });

    store.set(value, 1);
    assert_eq!(*calls.borrow(), 3);
    store.flush();
    assert_eq!(*calls.borrow(), 6);
}

#[test]
fn invalidation_flags_follow_declared_impact() {
    let mut store = StateStore::new();
    let paint = store.create(0u32, Invalidation::NEEDS_PAINT);
    let layout = store.create(0u32, Invalidation::NEEDS_LAYOUT);
    let animation = store.create(0u32, Invalidation::NEEDS_ANIMATION);
    let input = store.create(0u32, Invalidation::NEEDS_INPUT);
    store.batch(|store| {
        store.set(paint, 1);
        store.set(layout, 1);
        store.set(animation, 1);
        store.set(input, 1);
    });
    let expected = Invalidation::NEEDS_PAINT
        | Invalidation::NEEDS_LAYOUT
        | Invalidation::NEEDS_ANIMATION
        | Invalidation::NEEDS_INPUT;
    assert_eq!(store.pending_invalidation(), expected);
    assert_eq!(store.take_pending_invalidation(), expected);
    assert_eq!(store.pending_invalidation(), Invalidation::EMPTY);
}

#[test]
fn element_scoped_subscriptions_follow_live_instances() {
    let mut store = StateStore::new();
    let value = store.create(0u32, Invalidation::NEEDS_PAINT);
    let id = ElementId::ROOT.child(&zpui_core::id::Key::from("button"));
    let owner = SubscriptionOwner::element(id, 7);
    let global_log = Rc::new(RefCell::new(0));
    let element_log = Rc::new(RefCell::new(0));
    let sink = Rc::clone(&global_log);
    store.subscribe(value, SubscriptionOwner::Global, move |_, _| {
        *sink.borrow_mut() += 1
    });
    let element_sink = Rc::clone(&element_log);
    let subscription = store.subscribe(value, owner, move |_, _| *element_sink.borrow_mut() += 1);

    store.retain_element_owners(&[(id, 7)]);
    assert!(subscription.is_active(&store));
    store.set(value, 1);
    assert_eq!((*global_log.borrow(), *element_log.borrow()), (1, 1));

    store.retain_element_owners(&[(id, 8)]);
    assert!(!subscription.is_active(&store));
    store.set(value, 2);
    assert_eq!((*global_log.borrow(), *element_log.borrow()), (2, 1));
}

/// Repeated tracked updates must change the generation exactly when the
/// value differs, and notification count must equal change count.
#[test]
fn repeated_tracked_updates_property() {
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut store = StateStore::new();
    let value = store.create_tracked(0u32, Invalidation::NEEDS_COMPOSE);
    let notifications = Rc::new(RefCell::new(0u64));
    let sink = Rc::clone(&notifications);
    store.subscribe(value, SubscriptionOwner::Global, move |_, _| {
        *sink.borrow_mut() += 1
    });
    let mut current = 0u32;
    let mut expected_changes = 0u64;
    for _ in 0..256 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let next = (seed & 0xff) as u32;
        if next != current {
            expected_changes += 1;
        }
        store.set(value, next);
        current = next;
        assert_eq!(store.change_count(value.id()), expected_changes);
        assert_eq!(*notifications.borrow(), expected_changes);
    }
    assert_eq!(
        store.take_pending_invalidation(),
        if expected_changes > 0 {
            Invalidation::NEEDS_COMPOSE
        } else {
            Invalidation::EMPTY
        }
    );
}
