//! CPU-only tests for renderer integration into the paint phase.
//!
//! The spy below is a test observer, not a shipped graphics backend; actual
//! GPU rendering is verified in the wgpu backend crate.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use zpui_core::color::Color;
use zpui_core::geometry::{Point, Rect, Size};
use zpui_core::invalidation::Invalidation;
use zpui_core::style::{LayoutStyle, LayoutStyleExt};
use zpui_element::ElementSpec;
use zpui_renderer::{
    BufferDescriptor, BufferId, DrawList, FrameInfo, RenderError, Renderer, TextureDescriptor,
    TextureId, Viewport,
};
use zpui_runtime::{FrameScheduler, Ui};
use zpui_state::StateStore;

struct Root;

fn ui() -> Ui {
    Ui::new(
        ElementSpec::new::<Root>().with_style(LayoutStyle::fixed(100.0, 50.0)),
        Size::new(100.0, 50.0),
    )
    .unwrap()
}

fn draw_list(_: &Ui, viewport: &Viewport) -> Result<DrawList, RenderError> {
    let mut list = DrawList::new(Color::BLACK);
    list.fill_rect(
        Rect::new(Point::new(0.0, 0.0), viewport.logical_size),
        Color::rgb(10, 20, 30),
    );
    Ok(list)
}

struct SpyRenderer {
    log: Rc<RefCell<Vec<String>>>,
    fail: Rc<Cell<bool>>,
}

impl SpyRenderer {
    fn new(log: &Rc<RefCell<Vec<String>>>) -> Self {
        Self {
            log: Rc::clone(log),
            fail: Rc::new(Cell::new(false)),
        }
    }
}

impl Renderer for SpyRenderer {
    fn begin_frame(&mut self, info: FrameInfo) -> Result<(), RenderError> {
        self.log.borrow_mut().push(format!(
            "begin:{}:{}",
            info.frame, info.viewport.scale_factor
        ));
        if self.fail.get() {
            return Err(RenderError::Backend("forced failure".into()));
        }
        Ok(())
    }

    fn submit(&mut self, list: &DrawList) -> Result<(), RenderError> {
        list.validate()?;
        self.log.borrow_mut().push(format!("submit:{}", list.len()));
        Ok(())
    }

    fn end_frame(&mut self) -> Result<(), RenderError> {
        self.log.borrow_mut().push("end".into());
        Ok(())
    }

    fn resize(&mut self, size: zpui_renderer::PhysicalSize) -> Result<(), RenderError> {
        self.log
            .borrow_mut()
            .push(format!("resize:{}x{}", size.width, size.height));
        Ok(())
    }

    fn create_texture(&mut self, _: TextureDescriptor, _: &[u8]) -> Result<TextureId, RenderError> {
        Ok(TextureId::new(1))
    }

    fn update_texture(&mut self, _: TextureId, _: &[u8]) -> Result<(), RenderError> {
        Ok(())
    }

    fn destroy_texture(&mut self, _: TextureId) -> Result<(), RenderError> {
        Ok(())
    }

    fn create_buffer(&mut self, _: BufferDescriptor) -> Result<BufferId, RenderError> {
        Ok(BufferId::new(1))
    }

    fn write_buffer(&mut self, _: BufferId, _: u64, _: &[u8]) -> Result<(), RenderError> {
        Ok(())
    }

    fn destroy_buffer(&mut self, _: BufferId) -> Result<(), RenderError> {
        Ok(())
    }
}

type SpyHandle = (FrameScheduler, Rc<RefCell<Vec<String>>>, Rc<Cell<bool>>);

fn install(ui: &mut Ui) -> SpyHandle {
    let mut scheduler = FrameScheduler::new();
    let log = Rc::new(RefCell::new(Vec::new()));
    let renderer = SpyRenderer::new(&log);
    let fail = Rc::clone(&renderer.fail);
    scheduler.set_renderer(renderer);
    scheduler.set_draw_provider(draw_list);
    let _ = ui;
    (scheduler, log, fail)
}

#[test]
fn no_op_frames_do_not_render() {
    let mut ui = ui();
    let (mut scheduler, log, _) = install(&mut ui);
    for _ in 0..3 {
        let result = scheduler.run_frame(&mut ui).unwrap();
        assert!(!result.painted && !result.rendered);
    }
    assert!(log.borrow().is_empty());
}

#[test]
fn paint_invalidation_submits_exactly_one_frame() {
    let mut ui = ui();
    let (mut scheduler, log, _) = install(&mut ui);
    scheduler.invalidate(Invalidation::NEEDS_PAINT);
    let result = scheduler.run_frame(&mut ui).unwrap();
    assert!(result.painted && result.rendered);
    assert_eq!(
        *log.borrow(),
        vec!["resize:100x50", "begin:1:1", "submit:1", "end"]
    );

    let again = scheduler.run_frame(&mut ui).unwrap();
    assert!(!again.rendered);
    assert_eq!(log.borrow().len(), 4);
}

#[test]
fn resize_and_scale_reconfigure_the_renderer() {
    let mut ui = ui();
    let (mut scheduler, log, _) = install(&mut ui);
    scheduler.schedule_available(Size::new(200.0, 50.0));
    scheduler.run_frame(&mut ui).unwrap();
    scheduler.set_scale_factor(2.0).unwrap();
    scheduler.invalidate(Invalidation::NEEDS_PAINT);
    scheduler.run_frame(&mut ui).unwrap();

    let entries = log.borrow();
    assert!(entries.iter().any(|entry| entry == "resize:200x50"));
    assert!(entries.iter().any(|entry| entry == "resize:400x100"));
    assert!(entries.iter().any(|entry| entry == "begin:2:2"));
}

#[test]
fn renderer_errors_are_reported_and_recoverable() {
    let mut ui = ui();
    let (mut scheduler, log, fail) = install(&mut ui);
    fail.set(true);
    scheduler.invalidate(Invalidation::NEEDS_PAINT);
    let error = scheduler.run_frame(&mut ui).unwrap_err();
    assert!(matches!(error, zpui_runtime::UiError::Render(_)));
    assert_eq!(*log.borrow(), vec!["resize:100x50", "begin:1:1"]);

    fail.set(false);
    scheduler.invalidate(Invalidation::NEEDS_PAINT);
    let result = scheduler.run_frame(&mut ui).unwrap();
    assert!(result.rendered);
    assert_eq!(log.borrow().last().unwrap(), "end");
}

#[test]
fn invalid_draw_lists_are_reported() {
    let mut ui = ui();
    let (mut scheduler, _, _) = install(&mut ui);
    scheduler.set_draw_provider(|_, _| {
        let mut list = DrawList::new(Color::BLACK);
        list.push_clip(Rect::new(Point::new(0.0, 0.0), Size::new(1.0, 1.0)));
        Ok(list)
    });
    scheduler.invalidate(Invalidation::NEEDS_PAINT);
    let error = scheduler.run_frame(&mut ui).unwrap_err();
    assert!(matches!(
        error,
        zpui_runtime::UiError::Render(RenderError::UnbalancedClipStack)
    ));
}

#[test]
fn state_driven_paint_reaches_the_renderer() {
    let mut ui = ui();
    let (mut scheduler, log, _) = install(&mut ui);
    let mut store = StateStore::new();
    let color = store.create_tracked(0u32, Invalidation::NEEDS_PAINT);
    store.set(color, 1);
    let result = scheduler.run_frame_with_state(&mut ui, &mut store).unwrap();
    assert!(result.rendered);
    assert_eq!(
        *log.borrow(),
        vec!["resize:100x50", "begin:1:1", "submit:1", "end"]
    );
}
