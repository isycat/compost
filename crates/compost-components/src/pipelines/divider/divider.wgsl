struct Instance {
    @location(0) bounds: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) screen: vec4<f32>,
}


struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) bounds: vec4f,
    @location(1) @interpolate(flat) color: vec4f,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, instance: Instance) -> VertexOutput {
    let corners = array<vec2<f32>, 6>(vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0));
    // Whole-pixel geometry prevents MSAA from applying edge coverage twice.
    let point = mix(floor(instance.bounds.xy), ceil(instance.bounds.zw), corners[vertex]);
    var output: VertexOutput;
    output.position = vec4(point / instance.screen.xy * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
    output.bounds = instance.bounds;
    output.color = instance.color;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4f {
    let overlap = clamp(min(input.position.xy + vec2(0.5), input.bounds.zw) - max(input.position.xy - vec2(0.5), input.bounds.xy), vec2(0.0), vec2(1.0));
    let coverage = overlap.x * overlap.y;
    if compost_srgb_blend {
        return compost_scene_output(input.color) * coverage;
    }
    return vec4(input.color.rgb, input.color.a * coverage);
}
