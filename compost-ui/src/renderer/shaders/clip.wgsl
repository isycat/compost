struct Instance {
    @location(0) bounds: vec4f,
    @location(1) radii: vec4f,
    @location(2) exponents: vec4f,
    @location(3) viewport: vec2f,
    @location(4) ellipse: u32,
    @location(5) segments: u32,
}

fn contour(index: u32, mask: Instance) -> vec2f {
    let count = mask.segments + 1u;
    let corner = (index / count) % 4u;
    let t = f32(index % count) / f32(mask.segments);
    let half_size = mask.bounds.zw * 0.5;
    let radius = select(vec2f(mask.radii[corner]), half_size, mask.ellipse != 0u);
    let exponent = mask.exponents[corner];
    var q = vec2f(1.0 - t, t);
    if exponent == 2.0 {
        q = normalize(q);
    } else {
        q *= pow(pow(q.x, exponent) + pow(q.y, exponent), -1.0 / exponent);
    }
    switch corner {
        case 0u: { return radius - radius * q; }
        case 1u: { return vec2f(mask.bounds.z - radius.x, radius.y) + radius * vec2f(q.y, -q.x); }
        case 2u: { return mask.bounds.zw - radius + radius * q; }
        default: { return vec2f(radius.x, mask.bounds.w - radius.y) + radius * vec2f(-q.y, q.x); }
    }
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, mask: Instance) -> @builtin(position) vec4f {
    var point = mask.bounds.zw * 0.5;
    let part = vertex % 3u;
    if part != 0u {
        point = contour(vertex / 3u + part - 1u, mask);
    }
    let pixel = mask.bounds.xy + point;
    return vec4f(pixel / mask.viewport * vec2f(2, -2) + vec2f(-1, 1), 0, 1);
}

@fragment
fn fs_main() -> @location(0) vec4f {
    return vec4f(0);
}
