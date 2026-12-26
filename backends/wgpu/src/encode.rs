//! CPU-side translation of draw commands into batched vertex ranges.

use zpui_core::color::Color;
use zpui_renderer::{
    DrawCommand, DrawList, PhysicalRect, RenderError, TextureId, Viewport, to_physical_rect,
};

/// Which pipeline a batch uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchKind {
    /// Solid-color pipeline.
    Solid,
    /// Textured pipeline with one texture.
    Textured(TextureId),
}

/// One contiguous draw range in either vertex buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Batch {
    /// Pipeline selection.
    pub kind: BatchKind,
    /// Effective physical scissor rectangle.
    pub clip: PhysicalRect,
    /// First vertex in the matching vertex buffer.
    pub first: usize,
    /// Number of vertices to draw.
    pub count: usize,
}

/// Encoded vertices and ordered draw batches.
#[derive(Debug, Default)]
pub struct Encoded {
    /// Solid vertices, six floats per vertex (xy + rgba).
    pub solid_vertices: Vec<f32>,
    /// Textured vertices, eight floats per vertex (xy + uv + rgba).
    pub textured_vertices: Vec<f32>,
    /// Draw batches in command order.
    pub batches: Vec<Batch>,
}

fn intersect_stack(stack: &[PhysicalRect]) -> Option<PhysicalRect> {
    let mut current = stack.first().copied();
    for rect in &stack[1..] {
        let active = current?;
        current = active.intersect(*rect);
    }
    current.filter(|rect| !rect.is_empty())
}

fn same_batch(
    batch: &Batch,
    kind: BatchKind,
    clip: PhysicalRect,
    floats: usize,
    floats_per_vertex: usize,
) -> bool {
    batch.kind == kind
        && batch.clip == clip
        && (batch.first + batch.count) * floats_per_vertex == floats
}

fn push_batch(encoded: &mut Encoded, kind: BatchKind, clip: PhysicalRect, first: usize) {
    encoded.batches.push(Batch {
        kind,
        clip,
        first,
        count: 0,
    });
}

fn solid_quad(vertices: &mut Vec<f32>, rect: PhysicalRect, color: Color) {
    let [r, g, b, a] = color.to_f32_array();
    let x0 = rect.x as f32;
    let y0 = rect.y as f32;
    let x1 = (rect.x + rect.width) as f32;
    let y1 = (rect.y + rect.height) as f32;
    for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x0, y1), (x1, y0), (x1, y1)] {
        vertices.extend_from_slice(&[x, y, r, g, b, a]);
    }
}

fn textured_quad(
    vertices: &mut Vec<f32>,
    rect: PhysicalRect,
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
    color: zpui_core::color::Color,
) {
    let x0 = rect.x as f32;
    let y0 = rect.y as f32;
    let x1 = (rect.x + rect.width) as f32;
    let y1 = (rect.y + rect.height) as f32;
    let uvs = [
        (min_x, min_y),
        (max_x, min_y),
        (min_x, max_y),
        (min_x, max_y),
        (max_x, min_y),
        (max_x, max_y),
    ];
    let [red, green, blue, alpha] = color.to_f32_array();
    for ((x, y), (u, v)) in [(x0, y0), (x1, y0), (x0, y1), (x0, y1), (x1, y0), (x1, y1)]
        .into_iter()
        .zip(uvs)
    {
        vertices.extend_from_slice(&[x, y, u, v, red, green, blue, alpha]);
    }
}

/// Validates and encodes a draw list for a viewport.
pub fn encode(list: &DrawList, viewport: Viewport) -> Result<Encoded, RenderError> {
    list.validate()?;
    let physical = viewport.physical_size();
    let full = PhysicalRect {
        x: 0,
        y: 0,
        width: physical.width,
        height: physical.height,
    };
    let mut stack = vec![full];
    let mut encoded = Encoded::default();

    for command in list.commands().iter() {
        match *command {
            DrawCommand::PushClip(rect) => {
                let clipped = to_physical_rect(rect, viewport).unwrap_or(PhysicalRect {
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 0,
                });
                stack.push(clipped);
            }
            DrawCommand::PopClip => {
                stack.pop();
            }
            DrawCommand::FillRect { rect, color } => {
                let Some(rect) = to_physical_rect(rect, viewport) else {
                    continue;
                };
                let Some(clip) = intersect_stack(&stack) else {
                    continue;
                };
                let Some(rect) = rect.intersect(clip) else {
                    continue;
                };
                let kind = BatchKind::Solid;
                let first = encoded.solid_vertices.len() / 6;
                if !encoded.batches.last().is_some_and(|batch| {
                    same_batch(batch, kind, clip, encoded.solid_vertices.len(), 6)
                }) {
                    push_batch(&mut encoded, kind, clip, first);
                }
                solid_quad(&mut encoded.solid_vertices, rect, color);
                let last = encoded.batches.last_mut().expect("batch was pushed");
                last.count += 6;
            }
            DrawCommand::Border { rect, color, width } => {
                let Some(outer) = to_physical_rect(rect, viewport) else {
                    continue;
                };
                let Some(clip) = intersect_stack(&stack) else {
                    continue;
                };
                let thickness = ((width * viewport.scale_factor).round() as u32)
                    .max(1)
                    .min(outer.width.min(outer.height) / 2);
                if thickness == 0 {
                    continue;
                }
                let edges = [
                    PhysicalRect {
                        x: outer.x,
                        y: outer.y,
                        width: outer.width,
                        height: thickness,
                    },
                    PhysicalRect {
                        x: outer.x,
                        y: outer.y + outer.height - thickness,
                        width: outer.width,
                        height: thickness,
                    },
                    PhysicalRect {
                        x: outer.x,
                        y: outer.y + thickness,
                        width: thickness,
                        height: outer.height - 2 * thickness,
                    },
                    PhysicalRect {
                        x: outer.x + outer.width - thickness,
                        y: outer.y + thickness,
                        width: thickness,
                        height: outer.height - 2 * thickness,
                    },
                ];
                for edge in edges {
                    let Some(edge) = edge.intersect(clip) else {
                        continue;
                    };
                    let kind = BatchKind::Solid;
                    let first = encoded.solid_vertices.len() / 6;
                    if !encoded.batches.last().is_some_and(|batch| {
                        same_batch(batch, kind, clip, encoded.solid_vertices.len(), 6)
                    }) {
                        push_batch(&mut encoded, kind, clip, first);
                    }
                    solid_quad(&mut encoded.solid_vertices, edge, color);
                    let last = encoded.batches.last_mut().expect("batch was pushed");
                    last.count += 6;
                }
            }
            DrawCommand::TexturedQuad {
                rect,
                texture,
                uv,
                tint,
            } => {
                let Some(rect) = to_physical_rect(rect, viewport) else {
                    continue;
                };
                let Some(clip) = intersect_stack(&stack) else {
                    continue;
                };
                let Some(rect) = rect.intersect(clip) else {
                    continue;
                };
                let kind = BatchKind::Textured(texture);
                let first = encoded.textured_vertices.len() / 8;
                if !encoded.batches.last().is_some_and(|batch| {
                    same_batch(batch, kind, clip, encoded.textured_vertices.len(), 8)
                }) {
                    push_batch(&mut encoded, kind, clip, first);
                }
                textured_quad(
                    &mut encoded.textured_vertices,
                    rect,
                    uv.min_x,
                    uv.min_y,
                    uv.max_x,
                    uv.max_y,
                    tint,
                );
                let last = encoded.batches.last_mut().expect("batch was pushed");
                last.count += 6;
            }
        }
    }
    Ok(encoded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zpui_core::geometry::{Point, Rect, Size};
    use zpui_renderer::UvRect;

    fn view() -> Viewport {
        Viewport::new(Size::new(10.0, 10.0), 2.0).unwrap()
    }

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(Point::new(x, y), Size::new(w, h))
    }

    #[test]
    fn ordered_batches_and_clip_are_preserved() {
        let mut list = DrawList::new(Color::WHITE);
        list.fill_rect(rect(0.0, 0.0, 2.0, 2.0), Color::rgb(255, 0, 0))
            .textured_quad(rect(1.0, 1.0, 2.0, 2.0), TextureId::new(1), UvRect::FULL)
            .fill_rect(rect(2.0, 2.0, 2.0, 2.0), Color::rgb(0, 0, 255));
        let encoded = encode(&list, view()).unwrap();
        assert_eq!(encoded.batches.len(), 3);
        assert_eq!(encoded.batches[0].kind, BatchKind::Solid);
        assert_eq!(
            encoded.batches[1].kind,
            BatchKind::Textured(TextureId::new(1))
        );
        assert_eq!(encoded.batches[2].kind, BatchKind::Solid);
        assert_eq!(encoded.solid_vertices.len(), 72);
        assert_eq!(encoded.textured_vertices.len(), 48);
    }

    #[test]
    fn clipping_skips_outside_geometry() {
        let mut list = DrawList::new(Color::WHITE);
        list.push_clip(rect(0.0, 0.0, 2.0, 2.0))
            .fill_rect(rect(5.0, 5.0, 2.0, 2.0), Color::rgb(255, 0, 0))
            .fill_rect(rect(0.0, 0.0, 1.0, 1.0), Color::rgb(0, 0, 255))
            .pop_clip();
        let encoded = encode(&list, view()).unwrap();
        assert_eq!(encoded.batches.len(), 1);
        assert_eq!(encoded.solid_vertices.len(), 36);
        assert_eq!(encoded.batches[0].clip.width, 4);
    }

    #[test]
    fn border_becomes_four_solid_quads() {
        let mut list = DrawList::new(Color::WHITE);
        list.border(rect(0.0, 0.0, 4.0, 4.0), Color::BLACK, 0.5);
        let encoded = encode(&list, view()).unwrap();
        assert_eq!(encoded.batches.len(), 1);
        assert_eq!(encoded.batches[0].count, 24);
    }

    #[test]
    fn invalid_lists_are_rejected() {
        let mut list = DrawList::new(Color::WHITE);
        list.push_clip(rect(0.0, 0.0, 1.0, 1.0));
        assert!(encode(&list, view()).is_err());
    }
}
