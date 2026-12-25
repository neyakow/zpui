//! Runtime integration tests for hit testing, propagation and pointer flow.

use std::cell::RefCell;
use std::rc::Rc;

use zpui_core::geometry::{Point, Size};
use zpui_core::id::ElementId;
use zpui_core::style::{LayoutStyle, LayoutStyleExt};
use zpui_element::ElementSpec;
use zpui_input::{Event, Phase};
use zpui_runtime::Ui;
use zpui_runtime::prelude::*;

struct Root;
struct Panel;
struct Button;
struct Label;

type Log = Rc<RefCell<Vec<(Phase, ElementId, &'static str)>>>;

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

fn event_name(event: &Event) -> &'static str {
    match event {
        Event::PointerMoved { .. } => "moved",
        Event::PointerDown { .. } => "down",
        Event::PointerUp { .. } => "up",
        Event::PointerEnter { .. } => "enter",
        Event::PointerLeave { .. } => "leave",
        Event::PointerCancel { .. } => "cancel",
        Event::KeyDown { .. } => "key_down",
        Event::KeyUp { .. } => "key_up",
        Event::TextInput { .. } => "text",
        Event::FocusIn { .. } => "focus_in",
        Event::FocusOut { .. } => "focus_out",
    }
}

fn recorder(ui: &mut Ui) -> Log {
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&log);
    ui.set_event_handler(move |dispatch, _| {
        sink.borrow_mut()
            .push((dispatch.phase, dispatch.current, event_name(dispatch.event)));
    });
    log
}

#[test]
fn hit_test_resolves_nested_and_overlapping_elements() {
    let nested = ElementSpec::new::<Panel>()
        .with_key("a")
        .with_style(LayoutStyle::flex_row().with_size(
            zpui_core::style::length(40.0),
            zpui_core::style::length(50.0),
        ))
        .child(
            ElementSpec::new::<Label>()
                .with_key("inner")
                .with_style(LayoutStyle::fixed(10.0, 10.0)),
        );
    let ui = Ui::new(
        root(vec![nested, button("b", 40.0)]),
        Size::new(100.0, 50.0),
    )
    .unwrap();
    let panel_id = ui.tree().root.children[0].id;
    let inner_id = ui.tree().root.children[0].children[0].id;
    let b_id = ui.tree().root.children[1].id;

    assert_eq!(ui.hit_test(Point::new(5.0, 5.0)), Some(inner_id));
    assert_eq!(ui.hit_test(Point::new(20.0, 20.0)), Some(panel_id));
    assert_eq!(ui.hit_test(Point::new(45.0, 10.0)), Some(b_id));
    assert_eq!(ui.hit_test(Point::new(90.0, 10.0)), Some(ElementId::ROOT));
    assert_eq!(ui.hit_test(Point::new(200.0, 200.0)), None);
}

#[test]
fn clipping_visibility_and_interactivity_are_respected() {
    let clipped = ElementSpec::new::<Panel>()
        .with_key("clip")
        .with_style(LayoutStyle::fixed(40.0, 50.0).clipped())
        .child(
            ElementSpec::new::<Button>()
                .with_key("outside")
                .with_style(LayoutStyle::fixed(20.0, 20.0).absolute(30.0, 10.0)),
        );
    let passive = ElementSpec::new::<Button>()
        .with_key("passive")
        .with_style(LayoutStyle::fixed(20.0, 20.0).absolute(60.0, 10.0))
        .with_interactive(false);
    let hidden = ElementSpec::new::<Button>()
        .with_key("hidden")
        .with_style(LayoutStyle::fixed(20.0, 20.0).absolute(80.0, 10.0).hidden());

    let mut ui = Ui::new(root(vec![clipped, passive, hidden]), Size::new(100.0, 50.0)).unwrap();
    let clipped_id = ui.tree().root.children[0].id;
    let outside_id = ui.tree().root.children[0].children[0].id;
    let passive_id = ui.tree().root.children[1].id;
    let hidden_id = ui.tree().root.children[2].id;

    assert_eq!(ui.hit_test(Point::new(35.0, 15.0)), Some(outside_id));
    // Inside the child's bounds but outside the parent's clip.
    assert_eq!(ui.hit_test(Point::new(45.0, 15.0)), Some(ElementId::ROOT));
    assert_eq!(ui.hit_test(Point::new(65.0, 10.0)), Some(ElementId::ROOT));
    assert_ne!(ui.hit_test(Point::new(85.0, 15.0)), Some(hidden_id));
    assert_eq!(ui.hit_test(Point::new(85.0, 15.0)), Some(ElementId::ROOT));

    // A later interactive absolute node beats an earlier non-interactive one.
    let active = ElementSpec::new::<Button>()
        .with_key("active")
        .with_style(LayoutStyle::fixed(20.0, 20.0).absolute(60.0, 10.0));
    ui.compose(root(vec![
        ElementSpec::new::<Panel>()
            .with_key("clip")
            .with_style(LayoutStyle::fixed(40.0, 50.0))
            .child(
                ElementSpec::new::<Button>()
                    .with_key("outside")
                    .with_style(LayoutStyle::fixed(20.0, 20.0).absolute(30.0, 10.0)),
            ),
        ElementSpec::new::<Button>()
            .with_key("passive")
            .with_style(LayoutStyle::fixed(20.0, 20.0).absolute(60.0, 10.0))
            .with_interactive(false),
        active,
    ]))
    .unwrap();
    assert_eq!(ui.tree().root.children[1].id, passive_id);
    assert_eq!(ui.tree().root.children[0].id, clipped_id);
    assert_eq!(
        ui.hit_test(Point::new(70.0, 15.0)),
        Some(ui.tree().root.children[2].id)
    );
}

#[test]
fn propagation_visits_capture_target_then_bubble() {
    let panel = ElementSpec::new::<Panel>()
        .with_key("panel")
        .with_style(LayoutStyle::fixed(40.0, 50.0))
        .child(button("target", 10.0));
    let mut ui = Ui::new(root(vec![panel]), Size::new(100.0, 50.0)).unwrap();
    let root_id = ElementId::ROOT;
    let panel_id = ui.tree().root.children[0].id;
    let target_id = ui.tree().root.children[0].children[0].id;
    let log = recorder(&mut ui);

    assert!(
        ui.submit_event(Event::pointer_down(
            Point::new(5.0, 5.0),
            PointerButton::Primary
        ))
        .unwrap()
    );
    assert_eq!(
        *log.borrow(),
        vec![
            (Phase::Capture, root_id, "down"),
            (Phase::Capture, panel_id, "down"),
            (Phase::Target, target_id, "down"),
            (Phase::Bubble, panel_id, "down"),
            (Phase::Bubble, root_id, "down"),
        ]
    );
}

#[test]
fn stopping_propagation_prevents_later_phases() {
    let panel = ElementSpec::new::<Panel>()
        .with_key("panel")
        .with_style(LayoutStyle::fixed(40.0, 50.0))
        .child(button("target", 10.0));
    let mut ui = Ui::new(root(vec![panel]), Size::new(100.0, 50.0)).unwrap();
    let root_id = ElementId::ROOT;
    let panel_id = ui.tree().root.children[0].id;
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&log);
    let stop_once = Rc::new(std::cell::Cell::new(false));
    let stop_sink = Rc::clone(&stop_once);
    ui.set_event_handler(move |dispatch, context| {
        sink.borrow_mut().push((dispatch.phase, dispatch.current));
        if dispatch.current == panel_id && dispatch.phase == Phase::Capture && !stop_sink.get() {
            stop_sink.set(true);
            context.stop_propagation();
        }
    });

    ui.submit_event(Event::pointer_down(
        Point::new(5.0, 5.0),
        PointerButton::Primary,
    ))
    .unwrap();
    assert_eq!(
        *log.borrow(),
        vec![(Phase::Capture, root_id), (Phase::Capture, panel_id)]
    );

    // A later event has a fresh propagation context: the same handler no
    // longer stops, so all five phases are visited.
    log.borrow_mut().clear();
    ui.submit_event(Event::pointer_up(
        Point::new(5.0, 5.0),
        PointerButton::Primary,
    ))
    .unwrap();
    assert_eq!(log.borrow().len(), 5);
}

#[test]
fn pointer_moved_synthesizes_enter_and_leave() {
    let mut ui = Ui::new(root(vec![button("a", 20.0)]), Size::new(100.0, 50.0)).unwrap();
    let a_id = ui.tree().root.children[0].id;
    let log = recorder(&mut ui);

    ui.submit_event(Event::pointer_moved(Point::new(5.0, 5.0)))
        .unwrap();
    let target_events = |log: &Log| {
        log.borrow()
            .iter()
            .filter(|(phase, _, _)| *phase == Phase::Target)
            .map(|(_, id, name)| (*name, *id))
            .collect::<Vec<_>>()
    };
    assert_eq!(target_events(&log), vec![("enter", a_id), ("moved", a_id)]);
    log.borrow_mut().clear();

    ui.submit_event(Event::pointer_moved(Point::new(10.0, 10.0)))
        .unwrap();
    assert_eq!(target_events(&log), vec![("moved", a_id)]);

    log.borrow_mut().clear();
    ui.submit_event(Event::pointer_moved(Point::new(50.0, 10.0)))
        .unwrap();
    let transitions: Vec<_> = target_events(&log)
        .into_iter()
        .filter(|(name, _)| *name == "leave" || *name == "enter")
        .collect();
    assert_eq!(
        transitions,
        vec![("leave", a_id), ("enter", ElementId::ROOT)]
    );
}
