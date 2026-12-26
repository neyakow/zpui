//! wgpu implementation of the ZPUI renderer interface.
//!
//! All wgpu types are private to this crate. The first backend is an
//! offscreen render target; window surfaces attach in a later stage.

mod encode;
mod offscreen;
mod pipelines;
mod shaders;

pub use offscreen::OffscreenRenderer;
