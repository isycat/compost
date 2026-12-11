struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coords: vec2<f32>,
};

struct Uniforms {
    rect: vec4<f32>,
    opacity: f32,
    mip_level: f32,
    tint_mode: u32,
    tint: vec4<f32>,
    rotated_axes: vec2<f32>,
    clip_radius: f32,
    clip_inner: vec4f,
};
@group(0) @binding(0)
var<uniform> uniforms: Uniforms;

@vertex
fn vs_main(@location(0) position: vec2<f32>) -> VertexOutput {
    // Shared unit quad is (0,0)-(1,1); map it into the target rect so a single
    // indexed draw covers the image bounds.
    let centered = position * 2.0 - 1.0;
    let clip = uniforms.rect.xy + centered * uniforms.rect.zw + centered.yx * uniforms.rotated_axes;

    var out: VertexOutput;
    out.clip_position = vec4<f32>(clip, 0.0, 1.0);
    out.tex_coords = vec2<f32>(position.x, 1.0 - position.y);
    return out;
}

@group(1) @binding(0)
var t_diffuse: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

fn sample_image(in: VertexOutput) -> vec4<f32> {
    let color = textureSampleLevel(t_diffuse, image_sampler, in.tex_coords, uniforms.mip_level);
    // Resolve the filtered UNORM sample at 12 fractional bits before storing
    // it in the premultiplied 8-bit layer.
    let filtered = floor(color * 4096.) / 4096.;
    return ceil(filtered * 255. - 0.5) / 255.;
}

fn decode_srgb(srgb: vec3f) -> vec3f {
    return select(pow((srgb + 0.055) / 1.055, vec3f(2.4)), srgb / 12.92, srgb <= vec3f(0.04045));
}

fn encode_srgb(linear: vec3f) -> vec3f {
    let rgb = clamp(linear, vec3f(0.), vec3f(1.));
    return select(1.055 * pow(rgb, vec3f(1./2.4)) - 0.055, rgb * 12.92, rgb <= vec3f(0.0031308));
}

fn tinted_sample(color: vec4f) -> vec4f {
    if uniforms.tint_mode == 0u { return color; }
    let alpha = color.a * uniforms.tint.a;
    if uniforms.tint_mode == 1u {
        return vec4f(encode_srgb(uniforms.tint.rgb) * alpha, alpha);
    }
    let srgb = clamp(color.rgb / max(color.a, 0.000001), vec3f(0.0), vec3f(1.0));
    return vec4f(encode_srgb(decode_srgb(srgb) * uniforms.tint.rgb) * alpha, alpha);
}

@fragment
fn fs_distance_field(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = in.tex_coords * vec2f(textureDimensions(t_diffuse));
    let mask = textureSampleLevel(t_diffuse, image_sampler, in.tex_coords, 0.0).r;
    let distance = (mask * 255.0 - 128.0) / 32.0 - uniforms.mip_level;
    let gradient = vec2f(dpdx(distance), dpdy(distance));
    let squared_length = dot(gradient, gradient);
    let direction = select(gradient * inverseSqrt(max(squared_length, 0.0001)),
                           vec2f(0.7071), squared_length < 0.0001);
    let width = 0.65 * length(dpdx(texel) * direction.x + dpdy(texel) * direction.y);
    let linear = clamp(0.5 + distance / (2.0 * width), 0.0, 1.0);
    let coverage = select(linear, smoothstep(-width, width, distance), compost_srgb_blend);
    var alpha = coverage * uniforms.tint.a * uniforms.opacity;
    if uniforms.clip_radius > 0.0 {
        alpha *= circular_clip_coverage(in.clip_position.xy, uniforms.clip_inner, uniforms.clip_radius);
    }
    let ink = select(uniforms.tint.rgb, encode_srgb(uniforms.tint.rgb), compost_srgb_blend);
    return compost_scene_color_with_alpha(ink, alpha);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = tinted_sample(sample_image(in));
    var alpha = color.a * uniforms.opacity;
    if uniforms.clip_radius > 0.0 {
        alpha *= circular_clip_coverage(in.clip_position.xy, uniforms.clip_inner, uniforms.clip_radius);
    }
    let srgb = clamp(color.rgb / max(color.a, 0.000001), vec3f(0.0), vec3f(1.0));
    return compost_scene_color_with_alpha(select(decode_srgb(srgb), srgb, compost_srgb_blend), alpha);
}
