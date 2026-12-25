struct Uniforms {
    area_x: u32,
    area_y: u32,
    area_width: u32,
    area_height: u32,
    scale: u32,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var source_texture: texture_2d<f32>;
@group(0) @binding(2) var dest_texture: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(3) var linear_sampler: sampler;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let output_size = textureDimensions(dest_texture);
    let coord = global_id.xy;

    if coord.x >= output_size.x || coord.y >= output_size.y {
        return;
    }

    let scale = max(uniforms.scale, 1u);
    let scale_f = f32(scale);
    let area_origin = vec2<f32>(f32(uniforms.area_x), f32(uniforms.area_y));
    let tex_size = vec2<f32>(textureDimensions(source_texture));

    let coord_f = vec2<f32>(coord);
    let src_center = area_origin + (coord_f + vec2<f32>(0.5)) * scale_f;
    // Each tap averages two by two pixels, and together they take in every pixel once. A
    // single one would leave out most of what is thin, such as text.
    let taps = max(scale / 2u, 1u);
    let apart = scale_f / f32(taps);
    var color = vec4<f32>(0.0);
    for (var y = 0u; y < taps; y = y + 1u) {
        for (var x = 0u; x < taps; x = x + 1u) {
            let tap = (vec2<f32>(f32(x), f32(y)) - 0.5 * f32(taps - 1u)) * apart;
            color = color + textureSampleLevel(source_texture, linear_sampler, (src_center + tap) / tex_size, 0.0);
        }
    }
    color = color / f32(taps * taps);
    textureStore(dest_texture, coord, color);
}
