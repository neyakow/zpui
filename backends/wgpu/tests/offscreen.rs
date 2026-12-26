//! GPU-dependent tests: run with `--ignored` on a machine with an adapter.
//!
//! These tests render to an offscreen texture and read pixels back. They are
//! deliberately separate from the deterministic CPU-only test suites.

use zpui_core::color::Color;
use zpui_core::geometry::{Point, Rect, Size};
use zpui_renderer::{
    DrawList, FrameInfo, RenderError, Renderer, TextureDescriptor, TextureId, UvRect, Viewport,
};
use zpui_wgpu::OffscreenRenderer;

fn viewport(width: f32, height: f32) -> Viewport {
    Viewport::new(Size::new(width, height), 1.0).unwrap()
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * width + x) * 4) as usize;
    [
        pixels[index],
        pixels[index + 1],
        pixels[index + 2],
        pixels[index + 3],
    ]
}

#[test]
#[ignore = "requires a real GPU adapter; run explicitly with --ignored"]
fn solid_rects_and_scissor_render_to_texture() {
    let mut renderer = OffscreenRenderer::new(8, 8).unwrap();
    let mut list = DrawList::new(Color::rgba(0, 0, 0, 255));
    list.push_clip(rect(0.0, 0.0, 4.0, 4.0))
        .fill_rect(rect(0.0, 0.0, 8.0, 8.0), Color::rgb(255, 0, 0))
        .pop_clip()
        .fill_rect(rect(6.0, 6.0, 2.0, 2.0), Color::rgb(0, 0, 255));

    renderer
        .begin_frame(FrameInfo {
            frame: 1,
            viewport: viewport(8.0, 8.0),
        })
        .unwrap();
    renderer.submit(&list).unwrap();
    renderer.end_frame().unwrap();
    let pixels = renderer.read_pixels().unwrap();
    assert_eq!(pixels.len(), 8 * 8 * 4);
    assert_eq!(pixel(&pixels, 8, 1, 1), [255, 0, 0, 255]);
    assert_eq!(pixel(&pixels, 8, 5, 1), [0, 0, 0, 255]);
    assert_eq!(pixel(&pixels, 8, 7, 7), [0, 0, 255, 255]);
}

#[test]
#[ignore = "requires a real GPU adapter; run explicitly with --ignored"]
fn textured_quad_and_resize() {
    let mut renderer = OffscreenRenderer::new(4, 4).unwrap();
    let texture = renderer
        .create_texture(TextureDescriptor::new(1, 1), &[255, 0, 0, 255])
        .unwrap();
    let mut list = DrawList::new(Color::rgba(0, 0, 0, 255));
    list.textured_quad(rect(0.0, 0.0, 4.0, 4.0), texture, UvRect::FULL);
    renderer
        .begin_frame(FrameInfo {
            frame: 1,
            viewport: viewport(4.0, 4.0),
        })
        .unwrap();
    renderer.submit(&list).unwrap();
    renderer.end_frame().unwrap();
    assert_eq!(
        pixel(&renderer.read_pixels().unwrap(), 4, 2, 2),
        [255, 0, 0, 255]
    );

    renderer
        .resize(zpui_renderer::PhysicalSize::new(8, 8))
        .unwrap();
    let mut list = DrawList::new(Color::rgba(0, 0, 0, 255));
    list.fill_rect(rect(4.0, 4.0, 4.0, 4.0), Color::rgb(0, 255, 0));
    renderer
        .begin_frame(FrameInfo {
            frame: 2,
            viewport: viewport(8.0, 8.0),
        })
        .unwrap();
    renderer.submit(&list).unwrap();
    renderer.end_frame().unwrap();
    let pixels = renderer.read_pixels().unwrap();
    assert_eq!(pixels.len(), 8 * 8 * 4);
    assert_eq!(pixel(&pixels, 8, 6, 6), [0, 255, 0, 255]);
    assert_eq!(renderer.size(), zpui_renderer::PhysicalSize::new(8, 8));
}

#[test]
#[ignore = "requires a real GPU adapter; run explicitly with --ignored"]
fn resource_and_command_errors_are_reported() {
    let mut renderer = OffscreenRenderer::new(2, 2).unwrap();
    let buffer = renderer
        .create_buffer(zpui_renderer::BufferDescriptor {
            size: 16,
            usage: zpui_renderer::BufferUsage::UNIFORM,
        })
        .unwrap();
    renderer.write_buffer(buffer, 0, &[7; 16]).unwrap();
    assert!(matches!(
        renderer.write_buffer(buffer, 8, &[0; 16]),
        Err(RenderError::InvalidResource(_))
    ));
    renderer.destroy_buffer(buffer).unwrap();
    assert!(renderer.destroy_buffer(buffer).is_err());

    let mut invalid = DrawList::new(Color::BLACK);
    invalid.textured_quad(rect(0.0, 0.0, 1.0, 1.0), TextureId::INVALID, UvRect::FULL);
    renderer
        .begin_frame(FrameInfo {
            frame: 1,
            viewport: viewport(2.0, 2.0),
        })
        .unwrap();
    assert!(matches!(
        renderer.submit(&invalid),
        Err(RenderError::InvalidCommand { .. })
    ));
    renderer.end_frame().unwrap();
}
