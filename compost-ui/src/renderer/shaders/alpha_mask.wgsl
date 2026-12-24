struct Mask {
    bounds: vec4f,
    fade: vec4f,
    backdrop_origin: vec4f,
    source_info: vec4f,
    inverse_transform: vec4f,
    // Two points each: a place down the layer and the opacity there.
    ramp: array<vec4f, 3>,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> mask: Mask;
@group(0) @binding(2) var backdrop: texture_2d<f32>;

@group(0) @binding(3) var layer_sampler: sampler;

fn encoded_premul(pixel: vec4f) -> vec4f {
    let rgb = clamp(pixel.rgb / max(pixel.a, 0.000001), vec3f(0.0), vec3f(1.0));
    let encoded = select(1.055 * pow(rgb, vec3f(1.0 / 2.4)) - 0.055, 12.92 * rgb, rgb <= vec3f(0.0031308));
    return vec4f(encoded * pixel.a, pixel.a);
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    let positions = array(vec2f(-1.0, 1.0), vec2f(3.0, 1.0), vec2f(-1.0, -3.0));
    return vec4f(positions[index], 0.0, 1.0);
}

@fragment
fn fragment(@builtin(position) point: vec4f) -> @location(0) vec4f {
    let local = (point.xy - mask.bounds.xy) / mask.bounds.zw;
    if any(local < vec2f(0.0)) || any(local > vec2f(1.0)) {
        discard;
    }
    var coverage = 1.0;
    if mask.fade.x < 0.0 {
        coverage = ramp_at(local.y);
    } else if local.y < mask.fade.x {
        coverage = local.y / mask.fade.x;
    } else if local.y > mask.fade.y {
        coverage = (1.0 - local.y) / (1.0 - mask.fade.y);
    }
    var src: vec4f;
    if mask.backdrop_origin.w > 0.0 {
        let source_point = (point.xy - mask.source_info.xy) * mask.backdrop_origin.w + mask.inverse_transform.zw;
        let extent = vec2f(textureDimensions(source));
        let inside = clamp(min(source_point + 0.5, extent + 0.5 - source_point), vec2f(0.0), vec2f(1.0));
        return textureSampleLevel(source, layer_sampler, source_point / extent, 0.0) * (inside.x * inside.y);
    } else if mask.backdrop_origin.z > 0.0 {
        let axis = mask.inverse_transform.xy;
        let p = point.x * axis + point.y * vec2f(-axis.y, axis.x) + mask.inverse_transform.zw - 0.5;
        src = sample_bilinear(vec2i(floor(p)), fract(p));
    } else {
        let pixel = textureLoad(source, vec2i(point.xy - mask.source_info.xy), 0);
        // DstIn blends the layer with the gradient's quantized source alpha.
        let mask_alpha = round(coverage * 255.0) / 255.0;
        src = select(encoded_premul(pixel), pixel, mask.source_info.z > 0.0) * mask_alpha;
    }
    if src.a <= 0.0 || mask.fade.z <= 0.0 { discard; }
    let opacity = round(mask.fade.z * 255.0) / 255.0;
    let foreground = round(clamp(src, vec4f(0.0), vec4f(1.0)) * opacity * 255.0) / 255.0;
    if mask.source_info.w > 0.0 { return foreground; }
    var dst = vec4f(0.0);
    if mask.fade.w > 0.0 {
        let pixel = textureLoad(backdrop, vec2i(point.xy - mask.backdrop_origin.xy), 0);
        dst = select(encoded_premul(pixel), pixel, mask.source_info.w > 0.0);
    }
    let color = min(vec4f(1.0), foreground + round(dst * (1.0 - foreground.a) * 255.0) / 255.0);
    let straight = color.rgb / max(color.a, 0.000001);
    let linear = select(pow((straight + 0.055) / 1.055, vec3f(2.4)), straight / 12.92, straight <= vec3f(0.04045));
    return vec4f(linear * color.a, color.a);
}

fn ramp_at(place: f32) -> f32 {
    var last = mask.ramp[0].xy;
    if place <= last.x {
        return last.y;
    }
    for (var index = 1; index < 6; index++) {
        let pair = mask.ramp[index / 2];
        let next = select(pair.zw, pair.xy, index % 2 == 0);
        if place <= next.x {
            return mix(last.y, next.y, (place - last.x) / max(next.x - last.x, 0.000001));
        }
        last = next;
    }
    return last.y;
}

fn read_source(position: vec2i) -> vec4f {
    if any(position < vec2i(0)) || any(position >= vec2i(textureDimensions(source))) {
        return vec4f(0.0);
    }
    let pixel = textureLoad(source, position, 0);
    return select(encoded_premul(pixel), pixel, mask.source_info.z > 0.0);
}


fn sample_bilinear(base: vec2i, f: vec2f) -> vec4f {
    return mix(mix(read_source(base), read_source(base + vec2i(1, 0)), f.x),
               mix(read_source(base + vec2i(0, 1)), read_source(base + vec2i(1, 1)), f.x), f.y);
}
