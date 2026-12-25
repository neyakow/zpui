//! FrameScheduler integration with the typed application state store.

use std::cell::RefCell;
use std::rc::Rc;

use zpui_core::geometry::Size;
use zpui_core::invalidation::Invalidation;
use zpui_core::style::{LayoutStyle, LayoutStyleExt};
use zpui_element::ElementSpec;
use zpui_runtime::{FrameScheduler, Ui};
use zpui_state::{StateStore, SubscriptionOwner};

struct Root;
struct Button;

fn root(children: Vec<ElementSpec>) -> ElementSpec {
    ElementSpec::new::<Root>()
        .with_style(LayoutStyle::flex_row().with_size(
            zpui_core::style::length(100.0),
            zpui_core::style::length(50.0),
        ))
        .with_children(children)
}

fn button(key: &'static str) -> ElementSpec {
    ElementSpec::new::<Button>()
        .with_key(key)
        .with_style(LayoutStyle::fixed(20.0, 20.0))
}

fn ui() -> Ui {
    Ui::new(root(vec![button("a")]), Size::new(100.0, 50.0)).unwrap()
}

#[test]
fn state_changes_drive_the_correct_frame_phases() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    let mut store = StateStore::new();
    let text = store.create_tracked(
        0u32,
        Invalidation::NEEDS_COMPOSE | Invalidation::NEEDS_PAINT,
    );
    let color = store.create_tracked(0u32, Invalidation::NEEDS_PAINT);

    store.set(text, 1);
    store.set(color, 1);
    let result = scheduler.run_frame_with_state(&mut ui, &mut store).unwrap();
    assert!(result.composed && result.laid_out && result.painted);
    assert_eq!(result.pending, Invalidation::EMPTY);

    store.set(color, 2);
    let result = scheduler.run_frame_with_state(&mut ui, &mut store).unwrap();
    assert!(!result.composed && !result.laid_out);
    assert!(result.painted);
    assert_eq!(
        scheduler.run_frame(&mut ui).unwrap().pending,
        Invalidation::EMPTY
    );
}

#[test]
fn mutations_during_notification_reach_the_same_frame() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    let mut store = StateStore::new();
    let trigger = store.create(0u32, Invalidation::NEEDS_PAINT);
    let structure = store.create(0u32, Invalidation::NEEDS_COMPOSE);
    let handle = structure;
    store.subscribe(trigger, SubscriptionOwner::Global, move |store, _| {
        store.set(handle, 1);
    });

    store.set(trigger, 1);
    let result = scheduler.run_frame_with_state(&mut ui, &mut store).unwrap();
    assert!(result.composed && result.painted);
    assert_eq!(result.pending, Invalidation::EMPTY);
}

#[test]
fn batched_state_changes_coalesce_into_one_frame() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    let mut store = StateStore::new();
    let paint = store.create(0u32, Invalidation::NEEDS_PAINT);
    let layout = store.create(0u32, Invalidation::NEEDS_LAYOUT);
    store.batch(|store| {
        store.set(paint, 1);
        store.set(layout, 1);
    });

    let result = scheduler.run_frame_with_state(&mut ui, &mut store).unwrap();
    assert!(!result.composed && result.laid_out && result.painted);
    assert_eq!(result.pending, Invalidation::EMPTY);
}

#[test]
fn element_subscriptions_are_pruned_when_elements_are_removed() {
    let mut ui = ui();
    let child = &ui.tree().root.children[0];
    let owner = SubscriptionOwner::element(child.id, child.instance);
    let mut scheduler = FrameScheduler::new();
    let mut store = StateStore::new();
    let value = store.create(0u32, Invalidation::NEEDS_PAINT);
    let notifications = Rc::new(RefCell::new(0));
    let sink = Rc::clone(&notifications);
    let subscription = store.subscribe(value, owner, move |_, _| {
        *sink.borrow_mut() += 1;
    });

    store.set(value, 1);
    scheduler.run_frame_with_state(&mut ui, &mut store).unwrap();
    assert_eq!(*notifications.borrow(), 1);

    scheduler.schedule_compose(root(vec![]));
    scheduler.run_frame_with_state(&mut ui, &mut store).unwrap();
    assert!(ui.tree().root.children.is_empty());

    // Pruning happens at the start of a frame, before state notifications.
    scheduler.run_frame_with_state(&mut ui, &mut store).unwrap();
    store.set(value, 2);
    scheduler.run_frame_with_state(&mut ui, &mut store).unwrap();
    assert_eq!(*notifications.borrow(), 1);
    assert!(!subscription.is_active(&store));
}

#[test]
fn independent_stores_do_not_cross_invalidate() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    let mut changed = StateStore::new();
    let mut idle = StateStore::new();
    let value = changed.create(0u32, Invalidation::NEEDS_PAINT);
    let _other = idle.create(0u32, Invalidation::NEEDS_PAINT);

    changed.set(value, 1);
    assert!(
        !scheduler
            .run_frame_with_state(&mut ui, &mut idle)
            .unwrap()
            .painted
    );

    changed.set(value, 1);
    assert!(
        scheduler
            .run_frame_with_state(&mut ui, &mut changed)
            .unwrap()
            .painted
    );
}
