struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) rect: vec4<f32>,
    @location(2) color: vec4<f32>,
    @location(3) screen_size: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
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
    out.color = in.color;
    return out;
}

fn fragment_color(in: VertexOutput) -> vec4f {
    return in.color;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    return compost_scene_output(fragment_color(in));
}
