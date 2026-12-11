struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

struct SampleUniforms {
    origin: vec2<f32>,
    scale: vec2<f32>,
    uv_origin: vec2<f32>,
    uv_scale: vec2<f32>,
    tint: vec4<f32>,
    tint_mode: u32,
    rotation: f32,
    blur: vec2<f32>,
}

@group(0) @binding(0)
var atlas_texture: texture_2d<f32>;

@group(0) @binding(1)
var atlas_sampler: sampler;

@group(0) @binding(2)
var<uniform> uniforms: SampleUniforms;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    let positions = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
    );

    var out: VertexOutput;
    let padding = 3.0 * uniforms.blur;
    let quad_pos = positions[vertex_index] * (1.0 + 2.0 * padding) - padding;

    let centered = quad_pos - vec2<f32>(0.5, 0.5);
    let c = cos(uniforms.rotation);
    let s = sin(uniforms.rotation);
    let rotated = vec2<f32>(
        centered.x * c - centered.y * s,
        centered.x * s + centered.y * c
    );
    let pos = rotated + vec2<f32>(0.5, 0.5);

    out.clip_position = vec4<f32>(uniforms.origin + pos * uniforms.scale, 0.0, 1.0);
    out.uv = uniforms.uv_origin + quad_pos * uniforms.uv_scale;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var sampled = vec4f(0.0);
    if uniforms.blur.x > 0.0 {
        let texel = 1.0 / vec2f(textureDimensions(atlas_texture));
        let sigma = uniforms.blur * uniforms.uv_scale / texel;
        let radius = vec2i(ceil(sigma * 3.0));
        let start = uniforms.uv_origin - 0.5 * texel;
        let end = uniforms.uv_origin + uniforms.uv_scale + 0.5 * texel;
        var total_weight = 0.0;
        for (var y = -radius.y; y <= radius.y; y += 2) {
            let kernel_y = gaussian_pair(y, radius.y, sigma.y);
            for (var x = -radius.x; x <= radius.x; x += 2) {
                let kernel_x = gaussian_pair(x, radius.x, sigma.x);
                let weight = kernel_x.y * kernel_y.y;
                total_weight += weight;
                let uv = in.uv + vec2f(kernel_x.x, kernel_y.x) * texel;
                if all(uv >= start) && all(uv <= end) {
                    sampled += weight * textureSampleLevel(atlas_texture, atlas_sampler, uv, 0.0);
                }
            }
        }
        sampled /= total_weight;
    } else {
        sampled = textureSampleLevel(atlas_texture, atlas_sampler, in.uv, 0.0);
    }

    // tint_mode == 1u is Solid, 0u is Multiply (default)
    if (uniforms.tint_mode == 1u) {
        let alpha = sampled.a * uniforms.tint.a;
        return compost_scene_color_with_alpha(compost_scene_rgb(uniforms.tint.rgb), alpha);
    } else {
        // Atlas RGB already includes intrinsic coverage; only layer opacity remains.
        return compost_scene_premul(vec4<f32>(sampled.rgb * uniforms.tint.rgb * uniforms.tint.a, sampled.a * uniforms.tint.a));
    }
}

fn gaussian_pair(tap: i32, last: i32, sigma: f32) -> vec2f {
    let standard = vec2f(f32(tap), f32(tap + 1)) / sigma;
    let weights = exp(-0.5 * standard * standard);
    let second = select(0.0, weights.y, tap < last);
    let weight = weights.x + second;
    return vec2f(f32(tap) + second / weight, weight);
}
