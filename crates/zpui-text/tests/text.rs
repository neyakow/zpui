//! CPU-only typography tests using embedded OFL fonts.

use zpui_core::color::Color;
use zpui_core::geometry::{Point, Size};
use zpui_core::id::ElementId;
use zpui_core::id::Key;
use zpui_layout::{LayoutEngine, MeasureRequest};
use zpui_renderer::{DrawList, TextureId};
use zpui_text::{FontDatabase, FontFamily, TextEngine, TextStyle};

fn database() -> FontDatabase {
    let mut db = FontDatabase::new();
    db.load_font_bytes(include_bytes!("fonts/NotoSans.ttf").to_vec())
        .unwrap();
    db.load_font_bytes(include_bytes!("fonts/NotoSansArabic.ttf").to_vec())
        .unwrap();
    db.load_font_bytes(include_bytes!("fonts/ZenMaruGothic.ttf").to_vec())
        .unwrap();
    db
}

fn family(db: &FontDatabase, needle: &str) -> FontFamily {
    let name = db
        .family_names()
        .into_iter()
        .find(|name| {
            name.to_ascii_lowercase()
                .contains(&needle.to_ascii_lowercase())
        })
        .unwrap_or_else(|| panic!("no family containing {needle}: {:?}", db.family_names()));
    FontFamily::named(name)
}

fn engine() -> TextEngine {
    TextEngine::new(database())
}

#[test]
fn font_database_loads_families_and_resolves_fallback() {
    let db = database();
    assert!(db.has_family("Noto Sans"));
    let latin = db.resolve_family("Noto Sans").unwrap();
    let other = db.resolve_family("Zen Maru Gothic").unwrap();
    assert_ne!(latin, other);
}

#[test]
fn latin_and_vietnamese_measure_and_map_clusters() {
    let mut engine = engine();
    let db = database();
    let style = TextStyle::new(18.0, vec![family(&db, "Noto Sans")]);
    let latin = engine.measure("Hello ZPUI", &style, None).unwrap();
    assert!(latin.size.width > 0.0);
    assert!(latin.size.height > 0.0);
    assert!(!latin.glyphs.is_empty());

    let vietnamese = engine.measure("Tiếng Việt", &style, None).unwrap();
    assert!(vietnamese.size.width > 0.0);
    let clusters: Vec<(usize, usize)> = vietnamese
        .glyphs
        .iter()
        .map(|glyph| (glyph.cluster_start, glyph.cluster_end))
        .collect();
    assert!(clusters.iter().any(|&(start, end)| end > start));
    assert!(!vietnamese.glyphs_for_byte(0).is_empty());
}

#[test]
fn arabic_is_right_to_left_and_uses_joining() {
    let mut engine = engine();
    let db = database();
    let style = TextStyle::new(20.0, vec![family(&db, "Noto Sans Arabic")]);
    let layout = engine.measure("مرحبا بالعالم", &style, None).unwrap();
    assert!(layout.line_count() > 0);
    assert!(layout.lines[0].rtl);
    assert!(layout.glyphs.iter().all(|glyph| glyph.bidi_level % 2 == 1));
    assert!(layout.glyphs.len() >= 8);
}

#[test]
fn japanese_shapes_with_fallback_font() {
    let mut engine = engine();
    let db = database();
    let style = TextStyle::new(20.0, vec![family(&db, "Zen Maru")]);
    let layout = engine.measure("こんにちは世界", &style, None).unwrap();
    assert_eq!(layout.line_count(), 1);
    assert!(layout.glyphs.len() >= 7);
    assert!(layout.size.width > 0.0);
}

#[test]
fn mixed_script_text_resolves_multiple_fonts() {
    let mut engine = engine();
    let db = database();
    let style = TextStyle::new(
        18.0,
        vec![
            family(&db, "Noto Sans"),
            family(&db, "Noto Sans Arabic"),
            family(&db, "Zen Maru"),
        ],
    );
    let layout = engine
        .measure("Latin مرحبا こんにちは", &style, None)
        .unwrap();
    let fonts: std::collections::HashSet<_> =
        layout.glyphs.iter().map(|glyph| glyph.font).collect();
    assert!(fonts.len() > 1, "expected fallback fonts, got {fonts:?}");
}

#[test]
fn wrapping_and_baseline_metrics_are_available() {
    let mut engine = engine();
    let db = database();
    let style = TextStyle::new(14.0, vec![family(&db, "Noto Sans")]);
    let text = "ZPUI wraps words into multiple lines for layout measurement";
    let wrapped = engine.measure(text, &style, Some(40.0)).unwrap();
    assert!(
        wrapped.line_count() > 1,
        "lines={:?}, size={:?}, glyphs={}",
        wrapped.lines,
        wrapped.size,
        wrapped.glyphs.len()
    );
    assert!(wrapped.size.height > style.line_height);
    for line in &wrapped.lines {
        assert!(line.baseline > 0.0 && line.baseline <= line.height);
        assert!(line.width > 0.0);
    }
}

#[test]
fn repeated_layout_requests_are_cached() {
    let mut engine = engine();
    let db = database();
    let style = TextStyle::new(16.0, vec![family(&db, "Noto Sans")]);
    let first = engine.measure("cached text", &style, Some(120.0)).unwrap();
    assert_eq!(engine.cached_layouts(), 1);
    let second = engine.measure("cached text", &style, Some(120.0)).unwrap();
    assert_eq!(first, second);
    assert_eq!(engine.cached_layouts(), 1);
    engine.measure("other text", &style, None).unwrap();
    assert_eq!(engine.cached_layouts(), 2);
}

#[test]
fn measure_element_uses_bound_text() {
    let mut engine = engine();
    let db = database();
    let style = TextStyle::new(16.0, vec![family(&db, "Noto Sans")]);
    let id = ElementId::ROOT.child(&Key::from("label"));
    engine.bind(id, "Bound label", style).unwrap();
    let mut layout = LayoutEngine::new();
    let node = layout
        .create_leaf(zpui_core::style::LayoutStyle::default())
        .unwrap();
    let request = MeasureRequest {
        node,
        known_size: Size::ZERO,
        available: Size::new(200.0, 50.0),
        parent_size: Size::new(200.0, 50.0),
    };
    assert!(engine.measure_element(request, id).width > 0.0);
}

#[test]
fn rasterization_and_draw_emission_use_the_atlas() {
    let mut engine = engine();
    let db = database();
    let style =
        TextStyle::new(20.0, vec![family(&db, "Noto Sans")]).with_color(Color::rgb(120, 200, 255));
    let layout = engine.measure("Atlas", &style, None).unwrap();
    let placement = engine
        .rasterize_glyph(&layout.glyphs[0], &style)
        .unwrap()
        .expect("letter glyph has ink");
    assert!(placement.width > 0 && placement.height > 0);
    assert!(!engine.atlas().is_empty());
    assert!(engine.atlas().needs_upload());

    let mut list = DrawList::new(Color::BLACK);
    engine
        .append_text(
            &mut list,
            &layout,
            Point::new(8.0, 8.0),
            &style,
            TextureId::new(1),
        )
        .unwrap();
    assert_eq!(list.len(), layout.glyphs.len());
    list.validate().unwrap();
}

#[test]
fn measure_handler_drives_layout_intrinsic_size() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use zpui_core::style::LayoutStyle;
    use zpui_element::ElementSpec;
    use zpui_runtime::Ui;

    struct Label;
    let mut ui = Ui::new(
        ElementSpec::new::<Label>().with_style(LayoutStyle::default()),
        Size::new(200.0, 100.0),
    )
    .unwrap();
    let shared = Rc::new(RefCell::new(engine()));
    let db = database();
    let style = TextStyle::new(16.0, vec![family(&db, "Noto Sans")]);
    shared
        .borrow_mut()
        .bind(zpui_core::id::ElementId::ROOT, "Measured by ZPUI", style)
        .unwrap();
    let measure = Rc::clone(&shared);
    ui.set_measure_handler(move |request, id| measure.borrow_mut().measure_element(request, id));
    ui.compose(ElementSpec::new::<Label>().with_style(LayoutStyle::default()))
        .unwrap();
    let rect = ui.root_rect();
    assert!(rect.size.width > 40.0);
    assert!(rect.size.height > 10.0);
}
