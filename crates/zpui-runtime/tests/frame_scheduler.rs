//! Deterministic frame scheduler integration tests.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use zpui_core::geometry::{Point, Size};
use zpui_core::id::ElementId;
use zpui_core::style::{LayoutStyle, LayoutStyleExt};
use zpui_element::ElementSpec;
use zpui_input::Event;
use zpui_runtime::prelude::*;
use zpui_runtime::{FrameBudget, FrameScheduler, Invalidation, Ui};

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

fn button(key: &'static str, width: f32) -> ElementSpec {
    ElementSpec::new::<Button>()
        .with_key(key)
        .with_style(LayoutStyle::fixed(width, 20.0))
}

fn ui() -> Ui {
    Ui::new(root(vec![button("a", 20.0)]), Size::new(100.0, 50.0)).unwrap()
}

#[test]
fn no_op_frames_do_no_work() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    for expected in 1..=3 {
        let result = scheduler.run_frame(&mut ui).unwrap();
        assert_eq!(result.frame, expected);
        assert_eq!(result.events_processed, 0);
        assert!(!result.composed && !result.laid_out && !result.animated && !result.painted);
        assert_eq!(result.pending, Invalidation::EMPTY);
        assert_eq!(result.queued_events, 0);
    }
}

#[test]
fn paint_only_invalidation_does_not_compose_or_layout() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    scheduler.invalidate(Invalidation::NEEDS_PAINT);
    let result = scheduler.run_frame(&mut ui).unwrap();
    assert!(result.painted);
    assert!(!result.composed && !result.laid_out && !result.animated);
    assert_eq!(result.pending, Invalidation::EMPTY);
    assert_eq!(
        scheduler.run_frame(&mut ui).unwrap().pending,
        Invalidation::EMPTY
    );
}

#[test]
fn composition_invalidation_propagates_to_layout_and_paint() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    scheduler.schedule_compose(root(vec![button("a", 40.0)]));
    let result = scheduler.run_frame(&mut ui).unwrap();
    assert!(result.composed && result.laid_out && result.painted);
    assert_eq!(result.pending, Invalidation::EMPTY);

    let id = ui.tree().root.children[0].id;
    assert_eq!(ui.rect(id).unwrap().size.width, 40.0);
    assert_eq!(ui.hit_test(Point::new(30.0, 5.0)), Some(id));
    assert_eq!(ui.hit_test(Point::new(50.0, 5.0)), Some(ElementId::ROOT));
}

#[test]
fn multiple_invalidations_coalesce_into_one_frame() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    for _ in 0..4 {
        scheduler.invalidate(
            Invalidation::NEEDS_PAINT | Invalidation::NEEDS_LAYOUT | Invalidation::NEEDS_ANIMATION,
        );
    }
    let result = scheduler.run_frame(&mut ui).unwrap();
    assert!(result.animated && result.laid_out && result.painted);
    assert!(!result.composed);
    assert_eq!(result.pending, Invalidation::EMPTY);
    assert!(!scheduler.run_frame(&mut ui).unwrap().painted);
}

#[test]
fn invalidation_during_composition_is_deferred() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    let fired = Rc::new(Cell::new(false));
    let sink = Rc::clone(&fired);
    scheduler.set_compose_handler(move |context| {
        if !sink.get() {
            sink.set(true);
            context.invalidate(Invalidation::NEEDS_COMPOSE);
        }
    });
    scheduler.schedule_compose(root(vec![button("a", 30.0)]));

    let first = scheduler.run_frame(&mut ui).unwrap();
    assert!(first.composed);
    assert!(first.pending.contains(Invalidation::NEEDS_COMPOSE));
    assert!(first.pending.contains(Invalidation::NEEDS_LAYOUT));

    let second = scheduler.run_frame(&mut ui).unwrap();
    assert!(second.composed);
    assert_eq!(second.pending, Invalidation::EMPTY);
    assert_eq!(
        ui.tree().root.children[0].style,
        LayoutStyle::fixed(30.0, 20.0)
    );
    assert!(!scheduler.run_frame(&mut ui).unwrap().composed);
}

#[test]
fn events_queued_during_dispatch_are_processed_next_frame() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    let queued_once = Rc::new(Cell::new(false));
    let sink = Rc::clone(&queued_once);
    scheduler.set_frame_event_handler(move |dispatch, _, context| {
        if dispatch.phase == Phase::Target && !sink.get() {
            sink.set(true);
            context.queue_event(Event::text_input("second"));
        }
    });
    scheduler.queue_event(Event::key_down(KeyboardKey::Character('a')));

    let first = scheduler.run_frame(&mut ui).unwrap();
    assert_eq!(first.events_processed, 1);
    assert_eq!(first.queued_events, 1);
    assert!(first.pending.contains(Invalidation::NEEDS_INPUT));

    let second = scheduler.run_frame(&mut ui).unwrap();
    assert_eq!(second.events_processed, 1);
    assert_eq!(second.queued_events, 0);
    assert_eq!(second.pending, Invalidation::EMPTY);
    assert!(!scheduler.run_frame(&mut ui).unwrap().animated);
}

#[test]
fn event_budget_bounds_work_per_frame() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    scheduler.set_event_budget(FrameBudget::new(2).unwrap());
    for index in 0..5 {
        scheduler.queue_event(Event::text_input(format!("event-{index}")));
    }
    let counts: Vec<usize> = (0..4)
        .map(|_| scheduler.run_frame(&mut ui).unwrap().events_processed)
        .collect();
    assert_eq!(counts, vec![2, 2, 1, 0]);
    assert_eq!(scheduler.queued_events(), 0);
}

#[test]
fn continuous_enqueueing_cannot_starve_other_phases() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    scheduler.set_event_budget(FrameBudget::new(1).unwrap());
    scheduler.set_frame_event_handler(move |dispatch, _, context| {
        if dispatch.phase == Phase::Target {
            context.queue_event(Event::text_input("again"));
        }
    });
    scheduler.queue_event(Event::text_input("initial"));

    for _ in 0..5 {
        let result = scheduler.run_frame(&mut ui).unwrap();
        assert_eq!(result.events_processed, 1);
        assert_eq!(result.queued_events, 1);
        assert!(!result.composed && !result.laid_out && !result.painted);
    }
}

#[test]
fn phase_order_is_deterministic() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    let log = Rc::new(RefCell::new(Vec::new()));

    let sink = Rc::clone(&log);
    scheduler.set_frame_event_handler(move |dispatch, _, _| {
        if dispatch.phase == Phase::Target {
            sink.borrow_mut().push("input");
        }
    });
    let sink = Rc::clone(&log);
    scheduler.set_animation_handler(move |_| sink.borrow_mut().push("animation"));
    let sink = Rc::clone(&log);
    scheduler.set_compose_handler(move |_| sink.borrow_mut().push("compose"));
    let sink = Rc::clone(&log);
    scheduler.set_paint_handler(move |_| sink.borrow_mut().push("paint"));

    scheduler.invalidate(Invalidation::NEEDS_ANIMATION);
    scheduler.schedule_compose(root(vec![button("a", 25.0)]));
    scheduler.queue_event(Event::text_input("x"));

    let result = scheduler.run_frame(&mut ui).unwrap();
    assert!(result.animated && result.composed && result.laid_out && result.painted);
    assert_eq!(
        *log.borrow(),
        vec!["input", "animation", "compose", "paint"]
    );
}

#[test]
fn resize_is_applied_during_layout_phase() {
    let child = ElementSpec::new::<Button>()
        .with_key("outside")
        .with_style(LayoutStyle::fixed(20.0, 20.0).absolute(60.0, 10.0));
    let mut ui = Ui::new(root(vec![child]), Size::new(50.0, 50.0)).unwrap();
    let id = ui.tree().root.children[0].id;
    assert_eq!(ui.hit_test(Point::new(70.0, 15.0)), None);

    let mut scheduler = FrameScheduler::new();
    scheduler.schedule_available(Size::new(100.0, 50.0));
    let result = scheduler.run_frame(&mut ui).unwrap();
    assert!(result.laid_out && !result.composed);
    assert_eq!(ui.hit_test(Point::new(70.0, 15.0)), Some(id));
    assert_eq!(result.pending, Invalidation::EMPTY);
}

#[test]
fn composition_errors_are_reported_and_recoverable() {
    let mut ui = ui();
    let mut scheduler = FrameScheduler::new();
    let invalid = root(vec![
        button("dup", 10.0).with_key("x"),
        button("dup2", 10.0).with_key("x"),
    ]);
    scheduler.schedule_compose(invalid);

    assert!(scheduler.run_frame(&mut ui).is_err());
    assert_eq!(ui.tree().root.children.len(), 1);

    scheduler.schedule_compose(root(vec![button("ok", 35.0)]));
    let result = scheduler.run_frame(&mut ui).unwrap();
    assert!(result.composed && result.laid_out && result.painted);
    assert_eq!(
        ui.rect(ui.tree().root.children[0].id).unwrap().size.width,
        35.0
    );
    assert_eq!(
        scheduler.run_frame(&mut ui).unwrap().pending,
        Invalidation::EMPTY
    );
}
