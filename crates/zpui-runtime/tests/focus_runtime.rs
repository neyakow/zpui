//! Runtime integration tests for focus ownership and keyboard routing.

use std::cell::RefCell;
use std::rc::Rc;

use zpui_core::geometry::{Point, Size};
use zpui_core::id::ElementId;
use zpui_core::style::{LayoutStyle, LayoutStyleExt};
use zpui_element::ElementSpec;
use zpui_input::{Event, Phase};
use zpui_runtime::prelude::*;
use zpui_runtime::{FocusError, Ui};

struct Root;
struct Button;
struct Label;

fn root(children: Vec<ElementSpec>) -> ElementSpec {
    ElementSpec::new::<Root>()
        .with_style(LayoutStyle::flex_row().with_size(
            zpui_core::style::length(100.0),
            zpui_core::style::length(50.0),
        ))
        .with_children(children)
}

fn focusable(key: &'static str) -> ElementSpec {
    ElementSpec::new::<Button>()
        .with_key(key)
        .with_style(LayoutStyle::fixed(20.0, 20.0))
        .with_focusable(true)
}

fn three_buttons() -> Ui {
    Ui::new(
        root(vec![focusable("a"), focusable("b"), focusable("c")]),
        Size::new(100.0, 50.0),
    )
    .unwrap()
}

fn ids(ui: &Ui) -> Vec<ElementId> {
    ui.tree().root.children.iter().map(|node| node.id).collect()
}

#[test]
fn keyboard_events_route_to_focused_element_or_root() {
    let mut ui = three_buttons();
    let a = ids(&ui)[0];
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&log);
    ui.set_event_handler(move |dispatch, _| {
        sink.borrow_mut().push((dispatch.phase, dispatch.target));
    });

    ui.request_focus(a).unwrap();
    assert_eq!(ui.focused(), Some(a));
    log.borrow_mut().clear();

    ui.submit_event(Event::key_down(KeyboardKey::Character('x')))
        .unwrap();
    assert!(log.borrow().iter().all(|(_, target)| *target == a));
    assert_eq!(
        log.borrow()
            .iter()
            .filter(|(phase, _)| *phase == Phase::Target)
            .count(),
        1
    );

    log.borrow_mut().clear();
    ui.submit_event(Event::text_input("x")).unwrap();
    assert!(log.borrow().iter().all(|(_, target)| *target == a));

    log.borrow_mut().clear();
    ui.clear_focus();
    assert_eq!(ui.focused(), None);
    assert_eq!(
        log.borrow().as_slice(),
        &[(Phase::Capture, a), (Phase::Target, a), (Phase::Bubble, a)]
    );

    log.borrow_mut().clear();
    ui.submit_event(Event::key_up(KeyboardKey::Character('x')))
        .unwrap();
    assert!(
        log.borrow()
            .iter()
            .all(|(_, target)| *target == ElementId::ROOT)
    );
}

#[test]
fn focus_survives_update_and_reorder_but_not_replacement() {
    let mut ui = three_buttons();
    let original = ids(&ui);
    ui.request_focus(original[0]).unwrap();

    ui.compose(root(vec![focusable("a"), focusable("b"), focusable("c")]))
        .unwrap();
    assert_eq!(ui.focused(), Some(original[0]));

    ui.compose(root(vec![focusable("c"), focusable("b"), focusable("a")]))
        .unwrap();
    assert_eq!(ui.focused(), Some(original[0]));

    let replacement = ElementSpec::new::<Label>()
        .with_key("a")
        .with_style(LayoutStyle::fixed(20.0, 20.0))
        .with_focusable(true);
    ui.compose(root(vec![replacement, focusable("b"), focusable("c")]))
        .unwrap();
    assert_eq!(ui.focused(), None, "a replaced element must not keep focus");
}

#[test]
fn focus_is_cleared_when_owner_is_removed_or_becomes_unfocusable() {
    let mut ui = three_buttons();
    let a = ids(&ui)[0];
    ui.request_focus(a).unwrap();

    ui.compose(root(vec![focusable("b"), focusable("c")]))
        .unwrap();
    assert_eq!(ui.focused(), None);

    let mut ui = three_buttons();
    let a = ids(&ui)[0];
    ui.request_focus(a).unwrap();
    let unfocusable = ElementSpec::new::<Button>()
        .with_key("a")
        .with_style(LayoutStyle::fixed(20.0, 20.0));
    ui.compose(root(vec![unfocusable, focusable("b"), focusable("c")]))
        .unwrap();
    assert_eq!(ui.focused(), None);
}

#[test]
fn invalid_focus_requests_and_stale_targets_are_reported() {
    let mut ui = three_buttons();
    let a = ids(&ui)[0];
    let absent = ElementId::ROOT.child(&Key::from("absent"));
    assert_eq!(
        ui.request_focus(absent),
        Err(FocusError::UnknownElement(absent))
    );
    assert_eq!(
        ui.request_focus(ElementId::ROOT),
        Err(FocusError::NotFocusable(ElementId::ROOT))
    );

    ui.compose(root(vec![focusable("b"), focusable("c")]))
        .unwrap();
    assert!(ui.rect(a).is_none());
    let first = ui.tree().root.children[0].id;
    assert_eq!(ui.hit_test(Point::new(5.0, 5.0)), Some(first));
    assert!(!ui.submit_event(Event::focus_in(a)).unwrap());
    assert_eq!(ui.request_focus(a), Err(FocusError::UnknownElement(a)));
}

#[test]
fn focus_traversal_wraps_and_skips_hidden_elements() {
    let mut ui = three_buttons();
    let ids = ids(&ui);
    assert_eq!(ui.focus_next().unwrap(), Some(ids[0]));
    assert_eq!(ui.focus_next().unwrap(), Some(ids[1]));
    assert_eq!(ui.focus_next().unwrap(), Some(ids[2]));
    assert_eq!(ui.focus_next().unwrap(), Some(ids[0]));
    assert_eq!(ui.focus_previous().unwrap(), Some(ids[2]));

    let hidden = ElementSpec::new::<Button>()
        .with_key("hidden")
        .with_style(LayoutStyle::fixed(20.0, 20.0).absolute(60.0, 10.0).hidden())
        .with_focusable(true);
    let shown = focusable("shown");
    ui.compose(root(vec![hidden, shown])).unwrap();
    let shown_id = ui.tree().root.children[1].id;
    ui.clear_focus();
    assert_eq!(ui.focus_next().unwrap(), Some(shown_id));
    assert_eq!(ui.focus_next().unwrap(), Some(shown_id));

    ui.compose(root(vec![])).unwrap();
    assert_eq!(ui.focus_next().unwrap(), None);
    assert_eq!(ui.focus_previous().unwrap(), None);
}

#[test]
fn pointer_down_moves_focus_and_emits_notifications() {
    let mut ui = three_buttons();
    let ids = ids(&ui);
    ui.request_focus(ids[0]).unwrap();

    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&log);
    ui.set_event_handler(move |dispatch, _| {
        let interesting = matches!(
            dispatch.event,
            Event::FocusIn { .. } | Event::FocusOut { .. } | Event::PointerDown { .. }
        );
        if interesting && dispatch.phase == Phase::Target {
            sink.borrow_mut().push(dispatch.target);
        }
    });
    log.borrow_mut().clear();

    ui.submit_event(Event::pointer_down(
        Point::new(25.0, 5.0),
        PointerButton::Primary,
    ))
    .unwrap();
    assert_eq!(ui.focused(), Some(ids[1]));
    assert_eq!(*log.borrow(), vec![ids[0], ids[1], ids[1]]);
}
