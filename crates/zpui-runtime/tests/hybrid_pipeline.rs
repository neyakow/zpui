//! Cross-crate tests for the headless composition pipeline.

use zpui_core::geometry::Size;
use zpui_core::style::LayoutStyleExt;
use zpui_element::ElementSpec;
use zpui_layout::MeasureRequest;
use zpui_runtime::Ui;
use zpui_runtime::prelude::*;

struct Panel;
struct Button;
struct Label;

#[derive(Debug, PartialEq)]
struct Counter(u32);

fn panel(children: Vec<ElementSpec>) -> ElementSpec {
    let mut style = LayoutStyle::flex_row().with_size(
        zpui_core::style::length(100.0),
        zpui_core::style::length(50.0),
    );
    style.align_items = zpui_core::style::AlignItems::START;
    ElementSpec::new::<Panel>()
        .with_style(style)
        .with_children(children)
}

fn button(key: &'static str, width: f32) -> ElementSpec {
    ElementSpec::new::<Button>()
        .with_key(key)
        .with_style(LayoutStyle::fixed(width, 50.0))
}

#[test]
fn compose_reconcile_layout_pipeline() {
    let mut ui = Ui::new(
        panel(vec![button("a", 20.0), button("b", 30.0)]),
        Size::new(100.0, 50.0),
    )
    .unwrap();
    let ids: Vec<_> = ui.tree().root.children.iter().map(|node| node.id).collect();
    assert_eq!(ui.rect(ids[0]).unwrap().size.width, 20.0);
    assert_eq!(ui.rect(ids[1]).unwrap().origin.x, 20.0);
    assert_eq!(ui.root_rect().size.width, 100.0);

    ui.state_mut(ids[0]).unwrap().get_or_init(|| Counter(5));
    ui.compose(panel(vec![button("b", 30.0), button("a", 40.0)]))
        .unwrap();

    let reordered: Vec<_> = ui.tree().root.children.iter().map(|node| node.id).collect();
    assert_eq!(reordered[0], ids[1]);
    assert_eq!(reordered[1], ids[0]);
    assert_eq!(
        ui.state_mut(ids[0]).unwrap().get::<Counter>(),
        Some(&Counter(5))
    );
    assert_eq!(ui.rect(ids[1]).unwrap().size.width, 30.0);
    assert_eq!(ui.rect(ids[0]).unwrap().size.width, 40.0);
    assert_eq!(ui.rect(ids[0]).unwrap().origin.x, 30.0);
}

#[test]
fn root_size_change_recomputes_layout() {
    let growing =
        ElementSpec::new::<Button>().with_style(LayoutStyle::fixed(0.0, 10.0).with_grow(1.0));
    let root = |width: f32| {
        ElementSpec::new::<Panel>()
            .with_style(LayoutStyle::flex_row().with_size(
                zpui_core::style::length(width),
                zpui_core::style::length(10.0),
            ))
            .child(growing.clone())
    };
    let mut ui = Ui::new(root(100.0), Size::new(100.0, 10.0)).unwrap();
    let id = ui.tree().root.children[0].id;
    assert_eq!(ui.rect(id).unwrap().size.width, 100.0);
    ui.compose(root(250.0)).unwrap();
    assert_eq!(ui.rect(id).unwrap().size.width, 250.0);
    ui.set_available(Size::new(300.0, 10.0)).unwrap();
    assert_eq!(ui.rect(id).unwrap().size.width, 250.0);
}

#[test]
fn measure_handler_receives_element_identity() {
    let label = ElementSpec::new::<Label>()
        .with_key("title")
        .with_style(LayoutStyle::default());
    let mut ui = Ui::new(panel(vec![label]), Size::new(100.0, 50.0)).unwrap();
    let id = ui.tree().root.children[0].id;
    ui.set_measure_handler(move |request: MeasureRequest, measured_id| {
        assert_eq!(measured_id, id);
        let _ = request;
        Size::new(55.0, 12.0)
    });
    ui.compose(panel(vec![ElementSpec::new::<Label>().with_key("title")]))
        .unwrap();
    assert_eq!(ui.rect(id).unwrap().size.width, 55.0);
    assert_eq!(ui.rect(id).unwrap().size.height, 12.0);
}

#[test]
fn unknown_element_has_no_rect() {
    let mut ui = Ui::new(panel(vec![]), Size::new(100.0, 50.0)).unwrap();
    let removed = ElementSpec::new::<Button>().with_key("removed");
    ui.compose(panel(vec![removed])).unwrap();
    let id = ui.tree().root.children[0].id;
    ui.compose(panel(vec![])).unwrap();
    assert!(ui.rect(id).is_none());
}
