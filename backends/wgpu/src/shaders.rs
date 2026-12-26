//! WGSL shaders used by the offscreen backend.

/// Shared uniform: viewport size in physical pixels.
pub const UNIFORMS: &str = r#"
struct Uniforms {
    viewport: vec2<f32>,
    padding: vec2<f32>,
};
@group(0) @binding(0) var<uniform> uniforms: Uniforms;

fn to_ndc(position: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(
        position.x / uniforms.viewport.x * 2.0 - 1.0,
        1.0 - position.y / uniforms.viewport.y * 2.0
    );
}
"#;

/// Solid-color quad shader. Vertex stride is 24 bytes: xy + rgba.
pub const SOLID: &str = r#"
struct VertexIn {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
};
struct VertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(input: VertexIn) -> VertexOut {
    var output: VertexOut;
    output.clip_position = vec4<f32>(to_ndc(input.position), 0.0, 1.0);
    output.color = input.color;
    return output;
}

@fragment
fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    return input.color;
}
"#;

/// Textured quad shader. Vertex stride is 32 bytes: xy + uv + rgba.
pub const TEXTURED: &str = r#"
struct VertexIn {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};
struct VertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@group(1) @binding(0) var source: texture_2d<f32>;
@group(1) @binding(1) var source_sampler: sampler;

@vertex
fn vs_main(input: VertexIn) -> VertexOut {
    var output: VertexOut;
    output.clip_position = vec4<f32>(to_ndc(input.position), 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    return output;
}

@fragment
fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    return textureSample(source, source_sampler, input.uv) * input.color;
}
"#;
