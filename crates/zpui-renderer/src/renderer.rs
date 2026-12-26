//! Backend-neutral renderer lifecycle and resources.

use crate::command::DrawList;
use crate::error::RenderError;
use crate::geometry::{PhysicalSize, Viewport};

/// Information supplied at frame acquisition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameInfo {
    /// Monotonic frame number from the scheduler.
    pub frame: u64,
    /// Logical viewport and scale for this frame.
    pub viewport: Viewport,
}

/// Description of an RGBA8 texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureDescriptor {
    /// Width in texels.
    pub width: u32,
    /// Height in texels.
    pub height: u32,
    /// Optional debug label.
    pub label: &'static str,
}

impl TextureDescriptor {
    /// Creates a descriptor without a label.
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            label: "",
        }
    }
}

/// Buffer usage requested by the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferUsage(u8);

impl BufferUsage {
    /// Vertex data usage.
    pub const VERTEX: Self = Self(1);
    /// Uniform data usage.
    pub const UNIFORM: Self = Self(2);

    /// Combines two usage flags.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns whether a usage flag is present.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

/// Description of a GPU buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferDescriptor {
    /// Size in bytes.
    pub size: u64,
    /// Intended usage.
    pub usage: BufferUsage,
}

/// Handle for a backend buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferId(u64);

impl BufferId {
    /// Creates a handle. Backends choose the numeric value.
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the raw value.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Backend-independent renderer interface.
///
/// Frames are explicit: `begin_frame` → zero or more `submit` calls →
/// `end_frame`. Resource handles belong to one renderer instance and become
/// invalid when that renderer is dropped.
pub trait Renderer {
    /// Acquires a frame and stores its viewport configuration.
    fn begin_frame(&mut self, info: FrameInfo) -> Result<(), RenderError>;

    /// Records draw commands into the active frame.
    fn submit(&mut self, list: &DrawList) -> Result<(), RenderError>;

    /// Completes and submits the active frame without reading it back.
    fn end_frame(&mut self) -> Result<(), RenderError>;

    /// Reconfigures the render target for a new physical size.
    fn resize(&mut self, size: PhysicalSize) -> Result<(), RenderError>;

    /// Creates an RGBA8 texture from `pixels` (4 bytes per texel, row-major).
    fn create_texture(
        &mut self,
        descriptor: TextureDescriptor,
        pixels: &[u8],
    ) -> Result<crate::command::TextureId, RenderError>;

    /// Replaces a texture's pixels with new RGBA8 data.
    fn update_texture(
        &mut self,
        texture: crate::command::TextureId,
        pixels: &[u8],
    ) -> Result<(), RenderError>;

    /// Destroys a texture.
    fn destroy_texture(&mut self, texture: crate::command::TextureId) -> Result<(), RenderError>;

    /// Creates a buffer.
    fn create_buffer(&mut self, descriptor: BufferDescriptor) -> Result<BufferId, RenderError>;

    /// Writes bytes into a buffer at a byte offset.
    fn write_buffer(
        &mut self,
        buffer: BufferId,
        offset: u64,
        bytes: &[u8],
    ) -> Result<(), RenderError>;

    /// Destroys a buffer.
    fn destroy_buffer(&mut self, buffer: BufferId) -> Result<(), RenderError>;
}
