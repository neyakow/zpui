//! Backend-independent rendering vocabulary for ZPUI.
//!
//! This crate defines draw commands, viewport/coordinate semantics and a
//! small [`Renderer`] trait. It has no dependency on wgpu, windowing, the
//! runtime or the element tree. Backends implement the trait in their own
//! crates; no backend type appears in this API.

mod command;
mod error;
mod geometry;
mod renderer;

pub use command::{DrawCommand, DrawList, TextureId, UvRect};
pub use error::RenderError;
pub use geometry::{PhysicalRect, PhysicalSize, Viewport, to_physical_rect};
pub use renderer::{
    BufferDescriptor, BufferId, BufferUsage, FrameInfo, Renderer, TextureDescriptor,
};
