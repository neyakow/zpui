//! GPU-dependent glyph rendering tests (run with `-- --ignored`).
//!
//! These tests render glyphs from a real atlas texture and verify pixels.

use zpui_core::color::Color;
use zpui_core::geometry::{Point, Size};
use zpui_core::id::ElementId;
use zpui_core::id::Key;
use zpui_renderer::{DrawList, FrameInfo, Renderer, TextureDescriptor, TextureId, Viewport};
use zpui_text::{FontDatabase, FontFamily, TextEngine, TextStyle};
use zpui_wgpu::OffscreenRenderer;

fn database() -> FontDatabase {
    let mut db = FontDatabase::new();
    db.load_font_bytes(
        include_bytes!("../../../crates/zpui-text/tests/fonts/NotoSans.ttf").to_vec(),
    )
    .unwrap();
    db
}

fn latin_style(db: &FontDatabase, size: f32) -> TextStyle {
    let name = db
        .family_names()
        .into_iter()
        .find(|name| name.eq_ignore_ascii_case("Noto Sans"))
        .unwrap();
    TextStyle::new(size, vec![FontFamily::named(name)]).with_color(Color::WHITE)
}

fn ink(pixels: &[u8]) -> usize {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0] > 8 || pixel[1] > 8 || pixel[2] > 8)
        .count()
}

fn upload_atlas(renderer: &mut OffscreenRenderer, engine: &mut TextEngine, texture: TextureId) {
    if engine.atlas().needs_upload() {
        renderer
            .update_texture(texture, engine.atlas().pixels())
            .unwrap();
        engine.atlas_mut().mark_uploaded();
    }
}

fn draw(
    renderer: &mut OffscreenRenderer,
    engine: &mut TextEngine,
    list: &DrawList,
    width: f32,
    height: f32,
) -> Vec<u8> {
    renderer
        .begin_frame(FrameInfo {
            frame: 1,
            viewport: Viewport::new(Size::new(width, height), engine.scale()).unwrap(),
        })
        .unwrap();
    renderer.submit(list).unwrap();
    renderer.end_frame().unwrap();
    let _ = engine;
    renderer.read_pixels().unwrap()
}

#[test]
#[ignore = "requires a real GPU adapter; run explicitly with --ignored"]
fn glyph_atlas_renders_latin_pixels() {
    let mut renderer = OffscreenRenderer::new(256, 128).unwrap();
    let mut engine = TextEngine::new(database());
    let db = database();
    let style = latin_style(&db, 24.0);
    let layout = engine.measure("ZPUI", &style, None).unwrap();
    let mut list = DrawList::new(Color::BLACK);
    engine
        .append_text(
            &mut list,
            &layout,
            Point::new(8.0, 40.0),
            &style,
            TextureId::new(1),
        )
        .unwrap();
    let texture = renderer
        .create_texture(
            TextureDescriptor::new(engine.atlas().size().0, engine.atlas().size().1),
            engine.atlas().pixels(),
        )
        .unwrap();
    engine.atlas_mut().mark_uploaded();
    upload_atlas(&mut renderer, &mut engine, texture);
    let pixels = draw(&mut renderer, &mut engine, &list, 256.0, 128.0);
    assert!(ink(&pixels) > 100, "expected rasterized glyph pixels");
}

#[test]
#[ignore = "requires a real GPU adapter; run explicitly with --ignored"]
fn multiple_lines_render() {
    let mut renderer = OffscreenRenderer::new(256, 160).unwrap();
    let mut engine = TextEngine::new(database());
    let db = database();
    let style = latin_style(&db, 16.0);
    let layout = engine
        .measure("ZPUI wraps text into multiple lines", &style, Some(80.0))
        .unwrap();
    assert!(layout.line_count() > 1);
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
    let texture = renderer
        .create_texture(
            TextureDescriptor::new(engine.atlas().size().0, engine.atlas().size().1),
            engine.atlas().pixels(),
        )
        .unwrap();
    engine.atlas_mut().mark_uploaded();
    upload_atlas(&mut renderer, &mut engine, texture);
    let pixels = draw(&mut renderer, &mut engine, &list, 256.0, 160.0);
    let top: Vec<u8> = pixels[..80 * 256 * 4].to_vec();
    let bottom: Vec<u8> = pixels[80 * 256 * 4..].to_vec();
    assert!(ink(&top) > 20);
    assert!(ink(&bottom) > 20);
}

#[test]
#[ignore = "requires a real GPU adapter; run explicitly with --ignored"]
fn atlas_texture_update_changes_rendered_text() {
    let mut renderer = OffscreenRenderer::new(256, 128).unwrap();
    let mut engine = TextEngine::new(database());
    let db = database();
    let style = latin_style(&db, 24.0);
    let id = ElementId::ROOT.child(&Key::from("label"));
    engine.bind(id, "A", style.clone()).unwrap();
    let texture = renderer
        .create_texture(
            TextureDescriptor::new(engine.atlas().size().0, engine.atlas().size().1),
            engine.atlas().pixels(),
        )
        .unwrap();
    engine.atlas_mut().mark_uploaded();

    let layout = engine.measure("A", &style, None).unwrap();
    let mut list = DrawList::new(Color::BLACK);
    engine
        .append_text(&mut list, &layout, Point::new(8.0, 40.0), &style, texture)
        .unwrap();
    upload_atlas(&mut renderer, &mut engine, texture);
    let first = draw(&mut renderer, &mut engine, &list, 256.0, 128.0);

    engine.bind(id, "WWWW", style.clone()).unwrap();
    let layout = engine.measure("WWWW", &style, None).unwrap();
    let mut list = DrawList::new(Color::BLACK);
    engine
        .append_text(&mut list, &layout, Point::new(8.0, 40.0), &style, texture)
        .unwrap();
    upload_atlas(&mut renderer, &mut engine, texture);
    let second = draw(&mut renderer, &mut engine, &list, 256.0, 128.0);

    assert!(ink(&first) > 0 && ink(&second) > ink(&first));
}

#[test]
#[ignore = "requires a real GPU adapter; run explicitly with --ignored"]
fn scale_changes_glyph_raster_size() {
    let render_at = |scale: f32| -> usize {
        let mut renderer = OffscreenRenderer::new(256, 128).unwrap();
        let mut engine = TextEngine::new(database());
        engine.set_scale(scale).unwrap();
        let db = database();
        let style = latin_style(&db, 16.0);
        let layout = engine.measure("Scale", &style, None).unwrap();
        let mut list = DrawList::new(Color::BLACK);
        engine
            .append_text(
                &mut list,
                &layout,
                Point::new(8.0, 20.0),
                &style,
                TextureId::new(1),
            )
            .unwrap();
        let texture = renderer
            .create_texture(
                TextureDescriptor::new(engine.atlas().size().0, engine.atlas().size().1),
                engine.atlas().pixels(),
            )
            .unwrap();
        engine.atlas_mut().mark_uploaded();
        upload_atlas(&mut renderer, &mut engine, texture);
        ink(&draw(&mut renderer, &mut engine, &list, 256.0, 128.0))
    };
    let one = render_at(1.0);
    let two = render_at(2.0);
    assert!(one > 0 && two > one, "scale=1: {one}, scale=2: {two}");
}
