//! Real offscreen wgpu backend for solid rectangles, borders and textured quads.

use std::collections::HashMap;
use std::sync::mpsc;

use zpui_renderer::{
    BufferDescriptor, BufferId, BufferUsage, DrawList, FrameInfo, FrameInfo as Info, PhysicalSize,
    RenderError, Renderer, TextureDescriptor, TextureId,
};

use crate::encode::{BatchKind, Encoded, encode};
use crate::pipelines::{self, Pipelines, TARGET_FORMAT};

const INITIAL_VERTEX_FLOATS: usize = 1024;
const UNIFORM_BYTES: u64 = 16;

struct TextureEntry {
    #[allow(dead_code)]
    texture: wgpu::Texture,
    // Bind groups do not own texture views, so keep the view alive here.
    #[allow(dead_code)]
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    width: u32,
    height: u32,
}

struct BufferEntry {
    buffer: wgpu::Buffer,
    size: u64,
}

/// Offscreen wgpu renderer.
///
/// One instance owns one render target and all GPU resources created through
/// it. It is not `Sync`; adapters own it on the thread that drives frames.
/// Pixel readback is explicit and never part of frame completion.
pub struct OffscreenRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    target: wgpu::Texture,
    target_view: wgpu::TextureView,
    pipelines: Pipelines,
    uniform_buffer: wgpu::Buffer,
    solid_bind_group: wgpu::BindGroup,
    sampler: wgpu::Sampler,
    solid_vertex_buffer: wgpu::Buffer,
    textured_vertex_buffer: wgpu::Buffer,
    solid_capacity: usize,
    textured_capacity: usize,
    textures: HashMap<u64, TextureEntry>,
    buffers: HashMap<u64, BufferEntry>,
    next_texture: u64,
    next_buffer: u64,
    viewport: PhysicalSize,
    active_frame: Option<Info>,
    encoder: Option<wgpu::CommandEncoder>,
}

impl OffscreenRenderer {
    /// Creates a renderer with an RGBA8 offscreen target.
    pub fn new(width: u32, height: u32) -> Result<Self, RenderError> {
        let (device, queue) = probe_device()?;
        let pipelines = pipelines::create(&device);
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("zpui-uniforms"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let solid_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("zpui-uniform-bind-group"),
            layout: &pipelines.uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform_buffer,
                    offset: 0,
                    size: None,
                }),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("zpui-nearest-sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let solid_vertex_buffer = make_vertex_buffer(&device, INITIAL_VERTEX_FLOATS);
        let textured_vertex_buffer = make_vertex_buffer(&device, INITIAL_VERTEX_FLOATS);
        let (target, target_view) = make_target(&device, width, height)?;
        let renderer = Self {
            device,
            queue,
            target,
            target_view,
            pipelines,
            uniform_buffer,
            solid_bind_group,
            sampler,
            solid_vertex_buffer,
            textured_vertex_buffer,
            solid_capacity: INITIAL_VERTEX_FLOATS,
            textured_capacity: INITIAL_VERTEX_FLOATS,
            textures: HashMap::new(),
            buffers: HashMap::new(),
            next_texture: 1,
            next_buffer: 1,
            viewport: PhysicalSize::new(width, height),
            active_frame: None,
            encoder: None,
        };
        renderer.write_uniforms();
        Ok(renderer)
    }

    /// Returns the current physical target size.
    pub fn size(&self) -> PhysicalSize {
        self.viewport
    }

    /// Reads the completed target into tightly packed RGBA bytes.
    ///
    /// This blocks by design and must never be called in a frame hot path.
    pub fn read_pixels(&self) -> Result<Vec<u8>, RenderError> {
        if self.active_frame.is_some() {
            return Err(RenderError::FrameNotActive);
        }
        let bytes_per_row = align_256(self.viewport.width * 4);
        let size = bytes_per_row * self.viewport.height;
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("zpui-readback"),
            size: size as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("zpui-readback-encoder"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(self.viewport.height),
                },
            },
            wgpu::Extent3d {
                width: self.viewport.width,
                height: self.viewport.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = staging.slice(..);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        if let Err(error) = self.device.poll(wgpu::PollType::Wait) {
            return Err(RenderError::Backend(error.to_string()));
        }
        let mapped = receiver
            .recv()
            .map_err(|error| RenderError::Backend(error.to_string()))?;
        mapped.map_err(|error| RenderError::Backend(error.to_string()))?;
        let view = slice.get_mapped_range();
        let mut result =
            Vec::with_capacity((self.viewport.width * self.viewport.height * 4) as usize);
        for row in view.chunks_exact(bytes_per_row as usize) {
            result.extend_from_slice(&row[..(self.viewport.width * 4) as usize]);
        }
        drop(view);
        staging.unmap();
        Ok(result)
    }

    fn write_uniforms(&self) {
        let values = [
            self.viewport.width as f32,
            self.viewport.height as f32,
            0.0,
            0.0,
        ];
        self.queue
            .write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&values));
    }

    fn ensure_vertex_capacity(&mut self, needed: usize, textured: bool) -> Result<(), RenderError> {
        let current = if textured {
            self.textured_capacity
        } else {
            self.solid_capacity
        };
        if needed <= current {
            return Ok(());
        }
        let capacity = current.max(needed).next_power_of_two();
        let buffer = make_vertex_buffer(&self.device, capacity);
        if textured {
            self.textured_vertex_buffer = buffer;
            self.textured_capacity = capacity;
        } else {
            self.solid_vertex_buffer = buffer;
            self.solid_capacity = capacity;
        }
        Ok(())
    }
}

/// Requests an adapter/device pair. Selection prefers high performance and
/// falls back to any adapter wgpu exposes; no surface is involved.
pub fn probe_device() -> Result<(wgpu::Device, wgpu::Queue), RenderError> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
    }))
    .map_err(|error| RenderError::DeviceLost(error.to_string()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("zpui-offscreen"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::downlevel_defaults(),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| RenderError::ResourceCreationFailed(error.to_string()))?;
    Ok((device, queue))
}

fn align_256(value: u32) -> u32 {
    value.div_ceil(256) * 256
}

fn make_vertex_buffer(device: &wgpu::Device, floats: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("zpui-vertex-buffer"),
        size: (floats * 4) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn make_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> Result<(wgpu::Texture, wgpu::TextureView), RenderError> {
    if width == 0 || height == 0 {
        return Err(RenderError::InvalidViewport("zero-sized offscreen target"));
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("zpui-offscreen-target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    Ok((texture, view))
}

impl Renderer for OffscreenRenderer {
    fn begin_frame(&mut self, info: FrameInfo) -> Result<(), RenderError> {
        if self.active_frame.is_some() {
            return Err(RenderError::Backend("a frame is already active".into()));
        }
        let physical = info.viewport.physical_size();
        if physical != self.viewport {
            self.resize(physical)?;
        }
        self.active_frame = Some(info);
        self.encoder = Some(
            self.device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("zpui-frame-encoder"),
                }),
        );
        Ok(())
    }

    fn submit(&mut self, list: &DrawList) -> Result<(), RenderError> {
        let info = self.active_frame.ok_or(RenderError::FrameNotActive)?;
        let Encoded {
            solid_vertices,
            textured_vertices,
            batches,
        } = encode(list, info.viewport)?;
        self.ensure_vertex_capacity(solid_vertices.len(), false)?;
        self.ensure_vertex_capacity(textured_vertices.len(), true)?;
        if !solid_vertices.is_empty() {
            self.queue.write_buffer(
                &self.solid_vertex_buffer,
                0,
                bytemuck::cast_slice(&solid_vertices),
            );
        }
        if !textured_vertices.is_empty() {
            self.queue.write_buffer(
                &self.textured_vertex_buffer,
                0,
                bytemuck::cast_slice(&textured_vertices),
            );
        }

        let encoder = self.encoder.as_mut().ok_or(RenderError::FrameNotActive)?;
        let [red, green, blue, alpha] = list.clear_color.to_f32_array();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("zpui-offscreen-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.target_view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: f64::from(red),
                        g: f64::from(green),
                        b: f64::from(blue),
                        a: f64::from(alpha),
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        for batch in batches {
            if batch.count == 0 {
                continue;
            }
            pass.set_scissor_rect(
                batch.clip.x,
                batch.clip.y,
                batch.clip.width,
                batch.clip.height,
            );
            pass.set_bind_group(0, &self.solid_bind_group, &[]);
            match batch.kind {
                BatchKind::Solid => {
                    pass.set_pipeline(&self.pipelines.solid);
                    let start = (batch.first * 24) as u64;
                    let end = ((batch.first + batch.count) * 24) as u64;
                    pass.set_vertex_buffer(0, self.solid_vertex_buffer.slice(start..end));
                    pass.draw(0..batch.count as u32, 0..1);
                }
                BatchKind::Textured(texture) => {
                    let entry = self
                        .textures
                        .get(&texture.raw())
                        .ok_or(RenderError::InvalidResource("texture id is not live"))?;
                    pass.set_pipeline(&self.pipelines.textured);
                    pass.set_bind_group(1, &entry.bind_group, &[]);
                    let start = (batch.first * 32) as u64;
                    let end = ((batch.first + batch.count) * 32) as u64;
                    pass.set_vertex_buffer(0, self.textured_vertex_buffer.slice(start..end));
                    pass.draw(0..batch.count as u32, 0..1);
                }
            }
        }
        Ok(())
    }

    fn end_frame(&mut self) -> Result<(), RenderError> {
        let encoder = self.encoder.take().ok_or(RenderError::FrameNotActive)?;
        self.queue.submit(Some(encoder.finish()));
        self.active_frame = None;
        Ok(())
    }

    fn resize(&mut self, size: PhysicalSize) -> Result<(), RenderError> {
        if self.active_frame.is_some() {
            return Err(RenderError::Backend("cannot resize during a frame".into()));
        }
        let (target, target_view) = make_target(&self.device, size.width, size.height)?;
        self.target = target;
        self.target_view = target_view;
        self.viewport = size;
        self.write_uniforms();
        Ok(())
    }

    fn create_texture(
        &mut self,
        descriptor: TextureDescriptor,
        pixels: &[u8],
    ) -> Result<TextureId, RenderError> {
        if descriptor.width == 0 || descriptor.height == 0 {
            return Err(RenderError::InvalidResource("zero-sized texture"));
        }
        let row_bytes = descriptor.width * 4;
        let expected = (row_bytes * descriptor.height) as usize;
        if pixels.len() < expected {
            return Err(RenderError::InvalidResource(
                "texture pixel buffer is too small",
            ));
        }
        let padded = align_256(row_bytes);
        let mut padded_pixels = vec![0u8; (padded * descriptor.height) as usize];
        for row in 0..descriptor.height {
            let src = (row * row_bytes) as usize;
            let dst = (row * padded) as usize;
            padded_pixels[dst..dst + row_bytes as usize]
                .copy_from_slice(&pixels[src..src + row_bytes as usize]);
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(descriptor.label),
            size: wgpu::Extent3d {
                width: descriptor.width,
                height: descriptor.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &padded_pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(descriptor.height),
            },
            wgpu::Extent3d {
                width: descriptor.width,
                height: descriptor.height,
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("zpui-texture-bind-group"),
            layout: &self.pipelines.texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let raw = self.next_texture;
        self.next_texture += 1;
        self.textures.insert(
            raw,
            TextureEntry {
                texture,
                view,
                bind_group,
                width: descriptor.width,
                height: descriptor.height,
            },
        );
        Ok(TextureId::new(raw))
    }

    fn update_texture(&mut self, texture: TextureId, pixels: &[u8]) -> Result<(), RenderError> {
        let entry = self
            .textures
            .get(&texture.raw())
            .ok_or(RenderError::InvalidResource("texture id is not live"))?;
        let row_bytes = entry.width * 4;
        let expected = (row_bytes * entry.height) as usize;
        if pixels.len() < expected {
            return Err(RenderError::InvalidResource(
                "texture pixel buffer is too small",
            ));
        }
        let padded = align_256(row_bytes);
        let mut padded_pixels = vec![0u8; (padded * entry.height) as usize];
        for row in 0..entry.height {
            let src = (row * row_bytes) as usize;
            let dst = (row * padded) as usize;
            padded_pixels[dst..dst + row_bytes as usize]
                .copy_from_slice(&pixels[src..src + row_bytes as usize]);
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &entry.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &padded_pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(entry.height),
            },
            wgpu::Extent3d {
                width: entry.width,
                height: entry.height,
                depth_or_array_layers: 1,
            },
        );
        Ok(())
    }

    fn destroy_texture(&mut self, texture: TextureId) -> Result<(), RenderError> {
        if self.textures.remove(&texture.raw()).is_none() {
            return Err(RenderError::InvalidResource("texture id is not live"));
        }
        Ok(())
    }

    fn create_buffer(&mut self, descriptor: BufferDescriptor) -> Result<BufferId, RenderError> {
        if descriptor.size == 0 {
            return Err(RenderError::InvalidResource("zero-sized buffer"));
        }
        let mut usage = wgpu::BufferUsages::COPY_DST;
        if descriptor.usage.contains(BufferUsage::VERTEX) {
            usage |= wgpu::BufferUsages::VERTEX;
        }
        if descriptor.usage.contains(BufferUsage::UNIFORM) {
            usage |= wgpu::BufferUsages::UNIFORM;
        }
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("zpui-resource-buffer"),
            size: descriptor.size,
            usage,
            mapped_at_creation: false,
        });
        let raw = self.next_buffer;
        self.next_buffer += 1;
        self.buffers.insert(
            raw,
            BufferEntry {
                buffer,
                size: descriptor.size,
            },
        );
        Ok(BufferId::new(raw))
    }

    fn write_buffer(
        &mut self,
        buffer: BufferId,
        offset: u64,
        bytes: &[u8],
    ) -> Result<(), RenderError> {
        let entry = self
            .buffers
            .get(&buffer.raw())
            .ok_or(RenderError::InvalidResource("buffer id is not live"))?;
        if offset
            .checked_add(bytes.len() as u64)
            .is_none_or(|end| end > entry.size)
        {
            return Err(RenderError::InvalidResource("buffer write out of bounds"));
        }
        self.queue.write_buffer(&entry.buffer, offset, bytes);
        Ok(())
    }

    fn destroy_buffer(&mut self, buffer: BufferId) -> Result<(), RenderError> {
        if self.buffers.remove(&buffer.raw()).is_none() {
            return Err(RenderError::InvalidResource("buffer id is not live"));
        }
        Ok(())
    }
}
