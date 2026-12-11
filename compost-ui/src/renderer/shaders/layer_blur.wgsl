struct Blur {
    mapping: vec4u,
    settings: vec4i,
    weights: array<vec4f, 49>,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> blur: Blur;

@group(0) @binding(2) var layer_sampler: sampler;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    let positions = array(vec2f(-1.0, 1.0), vec2f(3.0, 1.0), vec2f(-1.0, -3.0));
    return vec4f(positions[index], 0.0, 1.0);
}

fn encoded_premul(pixel: vec4f) -> vec4f {
    let rgb = clamp(pixel.rgb / max(pixel.a, 0.000001), vec3f(0.0), vec3f(1.0));
    let encoded = select(1.055 * pow(rgb, vec3f(1.0 / 2.4)) - 0.055, 12.92 * rgb, rgb <= vec3f(0.0031308));
    return vec4f(encoded * pixel.a, pixel.a);
}

fn tap(location: vec2i) -> vec4f {
    let extent = vec2i(textureDimensions(source));
    if any(location < vec2i(0)) || any(location >= extent) {
        return vec4f(0.0);
    }
    let pixel = textureLoad(source, location, 0);
    if blur.settings.w == 1 {
        return encoded_premul(pixel);
    }
    return pixel;
}

fn sample_transparent(point: vec2f, extent: vec2f) -> vec4f {
    // Linear filtering clamps the edge texel. Outside its center, only the part inside the source contributes.
    let coverage = clamp(min(point + 0.5, extent + 0.5 - point), vec2f(0.0), vec2f(1.0));
    return textureSampleLevel(source, layer_sampler, point / extent, 0.0) * (coverage.x * coverage.y);
}

@fragment
fn fragment(@builtin(position) point: vec4f) -> @location(0) vec4f {
    let sample_point = point.xy * bitcast<f32>(blur.mapping.z) + bitcast<vec2f>(blur.mapping.xy);
    var result: vec4f;
    if blur.settings.z == 0 {
        if blur.mapping.w != 0u {
            return sample_transparent(sample_point, vec2f(textureDimensions(source)));
        }
        let coordinate = sample_point - 0.5;
        let base = vec2i(floor(coordinate));
        let frac = round(fract(coordinate) * 256.0) / 256.0;
        let upper = mix(tap(base), tap(base + vec2i(1, 0)), frac.x);
        let lower = mix(tap(base + vec2i(0, 1)), tap(base + vec2i(1, 1)), frac.x);
        result = mix(upper, lower, frac.y);
    } else {
        let location = vec2i(floor(sample_point));
        result = tap(location) * blur.weights[0].x;
        if blur.mapping.w != 0u {
            let dimension = vec2f(textureDimensions(source));
            let center = vec2f(location) + 0.5;
            for (var i = 1; i <= blur.settings.z; i += 2) {
                let j = min(i + 1, blur.settings.z);
                let first = blur.weights[i / 4][i % 4];
                let second = select(blur.weights[j / 4][j % 4], 0.0, i == j);
                let weight = first + second;
                if weight > 0.0 {
                    let step = vec2f(blur.settings.xy) * (f32(i) + second / weight);
                    result += (sample_transparent(center - step, dimension) + sample_transparent(center + step, dimension)) * weight;
                }
            }
            return result;
        }
        for (var i = 1; i <= blur.settings.z; i++) {
            let offset = blur.settings.xy * i;
            let pair = tap(location - offset) + tap(location + offset);
            result += pair * blur.weights[i / 4][i % 4];
        }
    }
    return result;
}
