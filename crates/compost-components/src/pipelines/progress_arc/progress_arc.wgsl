struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) rect: vec4f,
    @location(2) color: vec4f,
    @location(3) screen_size: vec2f,
    @location(4) stroke_start_sweep: vec3f,
    @location(5) cap: u32,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) rect: vec4f,
    @location(2) @interpolate(flat) color: vec4f,
    @location(3) @interpolate(flat) stroke_start_sweep: vec3f,
    @location(4) @interpolate(flat) cap: u32,
}

fn normalize_angle_degrees(angle: f32) -> f32 {
    var a = angle % 360.0;
    if (a < 0.0) {
        a = a + 360.0;
    }
    return a;
}

fn in_sweep(angle: f32, start: f32, sweep: f32) -> bool {
    if (sweep >= 360.0) {
        return true;
    }
    let end = start + sweep;
    if (end <= 360.0) {
        return angle >= start && angle <= end;
    }
    return angle >= start || angle <= (end - 360.0);
}

fn smooth_mask(distance_to_edge: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(0.0, aa, distance_to_edge);
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    let pixel_pos = in.rect.xy + in.position * in.rect.zw;
    let clip = vec2<f32>(
        (pixel_pos.x / in.screen_size.x) * 2.0 - 1.0,
        (pixel_pos.y / in.screen_size.y) * -2.0 + 1.0,
    );

    var out: VertexOutput;
    out.clip_position = vec4<f32>(clip, 0.0, 1.0);
    out.uv = in.position;
    out.rect = in.rect;
    out.color = in.color;
    out.stroke_start_sweep = in.stroke_start_sweep;
    out.cap = in.cap;
    return out;
}

fn fragment_color(in: VertexOutput) -> vec4f {
    let size = in.rect.zw;
    if (size.x <= 0.0 || size.y <= 0.0) {
        return vec4<f32>(0.0);
    }

    let pixel = in.rect.xy + in.uv * size;
    let center = in.rect.xy + size * 0.5;
    let p = pixel - center;

    let stroke = max(in.stroke_start_sweep.x, 0.0);
    let radius = (min(size.x, size.y) * 0.5) - (stroke * 0.5);
    if (radius <= 0.0 || stroke <= 0.0) {
        return vec4<f32>(0.0);
    }

    let d = length(p);
    let ring_edge = abs(d - radius) - (stroke * 0.5);

    var angle = degrees(atan2(p.y, p.x));
    if (angle < 0.0) {
        angle = angle + 360.0;
    }

    let start = normalize_angle_degrees(in.stroke_start_sweep.y);
    let sweep = clamp(in.stroke_start_sweep.z, 0.0, 360.0);
    if (sweep <= 0.0) {
        return vec4<f32>(0.0);
    }

    let aa = 1.0;

    var mask = 0.0;
    if (in_sweep(angle, start, sweep)) {
        mask = smooth_mask(ring_edge, aa);
    }

    if (in.cap == 1u && sweep < 360.0) {
        let end = start + sweep;
        let start_rad = radians(start);
        let end_rad = radians(end);

        let start_pos = vec2<f32>(cos(start_rad), sin(start_rad)) * radius;
        let end_pos = vec2<f32>(cos(end_rad), sin(end_rad)) * radius;

        let cap_radius = stroke * 0.5;
        let start_cap = length(p - start_pos) - cap_radius;
        let end_cap = length(p - end_pos) - cap_radius;

        mask = max(mask, smooth_mask(start_cap, aa));
        mask = max(mask, smooth_mask(end_cap, aa));
    }

    if (mask <= 0.0) {
        return vec4<f32>(0.0);
    }

    return vec4<f32>(in.color.rgb, in.color.a * mask);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4f {
    return compost_scene_output(fragment_color(input));
}
