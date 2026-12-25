//! A minimal headless application: recompose three times and inspect the
//! resulting layout. Run with `cargo run -p headless-counter`.

use zpui_core::geometry::Size;
use zpui_core::style::LayoutStyleExt;
use zpui_runtime::Ui;
use zpui_runtime::prelude::*;

struct Window;
struct Button;
struct Label;

#[derive(Debug, PartialEq)]
struct Clicks(u32);

fn window(count: u32) -> ElementSpec {
    let label = ElementSpec::new::<Label>()
        .with_key("title")
        .with_style(LayoutStyle::fixed(120.0, 20.0))
        .with_props(format!("Clicks: {count}"));
    let button = ElementSpec::new::<Button>()
        .with_key("increment")
        .with_style(LayoutStyle::fixed(60.0, 20.0));
    ElementSpec::new::<Window>()
        .with_style(LayoutStyle::flex_row().with_size(
            zpui_core::style::length(200.0),
            zpui_core::style::length(40.0),
        ))
        .with_children(vec![label, button])
}

fn main() {
    let mut ui =
        Ui::new(window(0), Size::new(200.0, 40.0)).expect("initial composition must succeed");
    let button_id = ui.tree().root.children[1].id;

    for count in 0..3 {
        // Simulate a retained-mode click: state lives on the live element.
        let clicks = ui
            .state_mut(button_id)
            .expect("button must exist")
            .get_or_init(|| Clicks(0));
        clicks.0 += 1;

        // In an immediate-mode app this call would happen on every frame.
        ui.compose(window(count + 1))
            .expect("recomposition must succeed");

        let label_rect = ui
            .rect(ui.tree().root.children[0].id)
            .expect("label has layout");
        let button_rect = ui.rect(button_id).expect("button has layout");
        println!(
            "frame {count}: label at ({:.0}, {:.0}) {:.0}x{:.0}, button at {:.0}, clicks={:?}",
            label_rect.origin.x,
            label_rect.origin.y,
            label_rect.size.width,
            label_rect.size.height,
            button_rect.origin.x,
            ui.state_mut(button_id)
                .and_then(|state| state.get::<Clicks>()),
        );
    }
}
