// A simple shader to copy a texture region.

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) uv_bounds: vec4<f32>,
};

fn triangle(in_vertex_index: u32) -> VertexOutput {
    // Generate a full-screen triangle using vertex indices.
    // This is a common trick to avoid needing a vertex buffer for a simple blit.
    let x = f32(i32(in_vertex_index) / 2) * 4.0 - 1.0;
    let y = f32(i32(in_vertex_index) % 2) * 4.0 - 1.0;

    var out: VertexOutput;
    out.clip_position = vec4<f32>(x, y, 0.0, 1.0);
    // Convert clip-space coordinates to UV coordinates [0, 1].
    // The Y-axis is flipped to match wgpu/Vulkan's coordinate system.
    out.uv = vec2<f32>(x * 0.5 + 0.5, y * -0.5 + 0.5);
    out.uv_bounds = vec4<f32>(0.0, 0.0, 1.0, 1.0);
    return out;
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    return triangle(index);
}

@group(0) @binding(2) var<uniform> source_region: vec4<f32>;

@vertex
fn vs_copy(@builtin(vertex_index) index: u32) -> VertexOutput {
    var out = triangle(index);
    out.uv *= source_region.xy;
    out.uv_bounds = vec4<f32>(source_region.zw, source_region.xy - source_region.zw);
    return out;
}

// Bindings for the source texture and sampler.
@group(0) @binding(0) var t_source: texture_2d<f32>;
@group(0) @binding(1) var s_source: sampler;

fn sample_source(in: VertexOutput) -> vec4<f32> {
    return textureSample(t_source, s_source, clamp(in.uv, in.uv_bounds.xy, in.uv_bounds.zw));
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Sample the source texture at the given UV coordinate and return its color.
    return sample_source(in);
}

@fragment
fn fs_clear() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}

fn linear_to_srgb(color: vec3<f32>) -> vec3<f32> {
    return select(
        1.055 * pow(max(color, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055,
        color * 12.92,
        color <= vec3<f32>(0.0031308),
    );
}

fn srgb_to_linear(color: vec3<f32>) -> vec3<f32> {
    return select(
        pow(max((color + 0.055) / 1.055, vec3<f32>(0.0)), vec3<f32>(2.4)),
        color / 12.92,
        color <= vec3<f32>(0.04045),
    );
}

@fragment
fn fs_encoded_to_srgb_attachment(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = sample_source(in);
    // The attachment re-encodes the RGB channels. Preserve encoded
    // premultiplication for the compositor and pixel readback.
    return vec4<f32>(srgb_to_linear(color.rgb), color.a);
}

@fragment
fn fs_encoded_to_linear(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = sample_source(in);
    // Scene filters receive linear premultiplied samples.
    let straight = color.rgb / max(color.a, 0.000001);
    return vec4<f32>(srgb_to_linear(straight) * color.a, color.a);
}

@fragment
fn fs_encoded_straight(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = sample_source(in);
    return vec4<f32>(color.rgb / max(color.a, 0.000001), color.a);
}

@fragment
fn fs_encoded_straight_srgb_attachment(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = sample_source(in);
    return vec4<f32>(srgb_to_linear(color.rgb / max(color.a, 0.000001)), color.a);
}

@fragment
fn fs_main_srgb(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = sample_source(in);
    // UNORM canvas targets require explicit encoding at presentation only.
    let alpha = color.a;
    let straight = color.rgb / max(alpha, 0.000001);
    return vec4<f32>(linear_to_srgb(straight) * alpha, alpha);
}
