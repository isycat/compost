override compost_srgb_blend: bool = false;

fn compost_encode_srgb(linear: vec3f) -> vec3f {
    return select(
        1.055 * pow(max(linear, vec3f(0.0)), vec3f(1.0 / 2.4)) - 0.055,
        linear * 12.92,
        linear <= vec3f(0.0031308),
    );
}

fn compost_decode_srgb(encoded: vec3f) -> vec3f {
    return select(
        pow(max((encoded + 0.055) / 1.055, vec3f(0.0)), vec3f(2.4)),
        encoded / 12.92,
        encoded <= vec3f(0.04045),
    );
}

fn compost_scene_rgb(linear: vec3f) -> vec3f {
    if compost_srgb_blend {
        return compost_encode_srgb(linear);
    }
    return linear;
}

fn compost_scene_straight(color: vec4f) -> vec4f {
    return vec4f(compost_scene_rgb(color.rgb), color.a);
}

fn compost_scene_color_with_alpha(color: vec3f, alpha: f32) -> vec4f {
    if compost_srgb_blend {
        let a = floor(clamp(alpha, 0.0, 1.0) * 255.0 + 0.5) / 255.0;
        let premul = floor(clamp(color, vec3f(0.0), vec3f(1.0)) * a * 255.0 + 0.5) / 255.0;
        return vec4f(premul, a);
    }
    return vec4f(color * alpha, alpha);
}

fn compost_scene_output(color: vec4f) -> vec4f {
    if compost_srgb_blend {
        return compost_scene_color_with_alpha(compost_encode_srgb(color.rgb), color.a);
    }
    return color;
}

fn compost_scene_premul(color: vec4f) -> vec4f {
    if compost_srgb_blend {
        return compost_scene_color_with_alpha(
            compost_encode_srgb(color.rgb / max(color.a, 0.000001)), color.a,
        );
    }
    return color;
}
fn circular_clip_coverage(point: vec2f, inner: vec4f, radius: f32) -> f32 {
    let offset = max(max(inner.xy - point, point - inner.zw), vec2f(0.0));
    return clamp(radius + 0.5 - length(offset), 0.0, 1.0);
}

