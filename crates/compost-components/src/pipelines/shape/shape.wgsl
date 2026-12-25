const MODE_FILL: f32 = 0.0;
const MODE_OUTLINE: f32 = 1.0;
const MODE_SCALED_FILL: f32 = 2.0;
const MODE_RIPPLE_FILL: f32 = 3.0;
const MODE_RIPPLE_OUTLINE: f32 = 4.0;
const MODE_RIPPLE_FILLED_OUTLINE: f32 = 5.0;
const MODE_SHADOW: f32 = 6.0;
const MODE_ELEVATION_SHADOW: f32 = 7.0;
const MODE_CLIPPED_FILL: f32 = 8.0;
const MODE_VERTICAL_GRADIENT: f32 = 9.0;
const MODE_CLIPPED_VERTICAL_GRADIENT: f32 = 10.0;
const MODE_CLIPPED_OUTLINE: f32 = 11.0;
const MODE_GRADIENT_BAND: f32 = 12.0;
const MODE_FRACTIONAL_RECT: f32 = 13.0;
const SHADOW_ROWS: i32 = 6;

const EPS_DISCARD: f32 = 0.001;

@group(0) @binding(0)
var shadow_backdrop: texture_2d<f32>;

struct VertexInput {
    @location(0) position: vec2f,
    @location(1) corner_radii: vec4f,
    @location(2) corner_g2: vec4f,
    @location(3) primary_color: vec4f,
    @location(4) border_color: vec4f,
    @location(5) ripple_params: vec4f,
    @location(6) ripple_color: vec4f,
    @location(7) rect: vec4f,
    @location(8) scene: vec4f,
    @location(9) screen_size_mode_width: vec4f,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4f,
    @location(0) local_pos: vec2f, // Normalized object space (scaled in fragment)
    @location(1) @interpolate(flat) corner_radii: vec4f,
    @location(2) @interpolate(flat) corner_g2: vec4f,
    @location(3) @interpolate(flat) primary_color: vec4f,
    @location(4) @interpolate(flat) border_color: vec4f,
    @location(5) @interpolate(flat) ripple_params: vec4f,
    @location(6) @interpolate(flat) ripple_color: vec4f,
    @location(7) @interpolate(flat) size: vec2f,
    @location(8) @interpolate(flat) scene: vec4f,
    @location(9) @interpolate(flat) render_mode: f32,
    @location(10) @interpolate(flat) border_width: f32,
    @location(11) @interpolate(flat) shadow_corner: vec4f,
    @location(12) @interpolate(flat) shadow_edge: vec2f,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    let screen_dimensions = in.screen_size_mode_width.xy;
    let render_mode = in.screen_size_mode_width.z;
    let border_width = in.screen_size_mode_width.w;

    // `in.position` is the unit quad vertex (0,0 to 1,1).
    let instance_pos = in.rect.xy;
    let instance_size = in.rect.zw;
    // A whole pixel around the shape keeps the quad's own edge out of partly covered pixels.
    let aa_pad = select(1.0, 0.0, render_mode == MODE_FRACTIONAL_RECT);
    let gaussian_pad = select(aa_pad, 3.0 * border_width, render_mode == MODE_SHADOW);
    let pad = select(gaussian_pad, border_width, render_mode == MODE_ELEVATION_SHADOW);

    // Calculate the vertex's final pixel position.
    let pixel_pos = instance_pos - pad + in.position * (instance_size + 2.0 * pad);

    // Convert final pixel position to NDC for the rasterizer.
    let clip_pos = vec2<f32>(
        (pixel_pos.x / screen_dimensions.x) * 2.0 - 1.0,
        (pixel_pos.y / screen_dimensions.y) * -2.0 + 1.0
    );

    var out: VertexOutput;
    out.clip_position = vec4<f32>(clip_pos, 0.0, 1.0);

    // local_pos is normalized object space (so `local_pos * size` yields pixels).
    out.local_pos = in.position - 0.5
        + (2.0 * in.position - 1.0) * pad / max(instance_size, vec2f(EPS_DISCARD));
    out.corner_radii = in.corner_radii;
    out.corner_g2 = in.corner_g2;
    out.primary_color = in.primary_color;
    out.shadow_corner = vec4f(0.0);
    out.shadow_edge = vec2f(0.0);
    if render_mode == MODE_ELEVATION_SHADOW {
        let alpha_byte = in.primary_color.a * 255.0;
        out.primary_color = vec4f(
            round(encode_srgb(in.primary_color.rgb) * alpha_byte) / max(alpha_byte, 1.0),
            in.primary_color.a);
        if border_width > 0.0 && all(in.corner_radii == vec4f(in.corner_radii.x))
            && in.corner_radii.x >= 0.0 && (in.corner_radii.x == 0.0 || all(in.corner_g2 == vec4f(2.0))) {
            let outer = in.corner_radii.x + border_width;
            let blur = border_width * (1.0 + in.border_color.x) / in.border_color.y;
            let inset = min(max(outer, blur), min(instance_size.x, instance_size.y) * 0.5 + border_width);
            let diagonal = inset / (sqrt(2.0) * (outer - inset) - outer);
            out.shadow_corner = vec4f(inset, outer, diagonal, inset / blur);
            out.shadow_edge = normalize(vec2f(outer - inset, -outer - inset));
        }
    }
    out.border_color = in.border_color;
    out.ripple_params = in.ripple_params;
    out.ripple_color = in.ripple_color;
    out.size = instance_size;
    out.scene = in.scene;
    if render_mode == MODE_FRACTIONAL_RECT {
        out.scene.w = screen_dimensions.y;
    }
    out.render_mode = render_mode;
    out.border_width = border_width;
    return out;
}

// p: point to sample (in object space, centered at 0,0)
// b: half-size of the box
// r: corner radii (tl, tr, br, bl) -> (x, y, z, w)
// k: exponent for p-norm per corner
fn sample_g2_rounded_box(p: vec2f, b: vec2f, r: vec4f, k: vec4f) -> vec3f {
    // Select radius based on the quadrant p is in.
    // In our local coordinates, p.y is negative for the top half and positive for the bottom half.
    var radius: f32;
    var corner_k: f32;
    if (p.y < 0.0) { // Top half
        if (p.x < 0.0) { // Top-Left
            radius = r.x;
            corner_k = k.x;
        } else { // Top-Right
            radius = r.y;
            corner_k = k.y;
        }
    } else { // Bottom half
        if (p.x < 0.0) { // Bottom-Left
            radius = r.w;
            corner_k = k.w;
        } else { // Bottom-Right
            radius = r.z;
            corner_k = k.z;
        }
    }

    let q = abs(p) - b + radius;

    let v_x = max(q.x, 0.0);
    let v_y = max(q.y, 0.0);

    var dist_corner_shape: f32;
    if abs(corner_k - 2.0) < 0.001 {
        dist_corner_shape = length(vec2f(v_x, v_y));
    } else {
        if v_x == 0.0 && v_y == 0.0 {
            dist_corner_shape = 0.0;
        } else {
            dist_corner_shape = pow(pow(v_x, corner_k) + pow(v_y, corner_k), 1.0 / corner_k);
        }
    }

    var gradient: vec2f;
    if dist_corner_shape > 0.0 {
        gradient = pow(vec2f(v_x, v_y) / dist_corner_shape, vec2f(corner_k - 1.0));
    } else if q.x > q.y {
        gradient = vec2f(1.0, 0.0);
    } else {
        gradient = vec2f(0.0, 1.0);
    }
    return vec3f(dist_corner_shape + min(max(q.x, q.y), 0.0) - radius, gradient * sign(p));
}

fn is_ellipse(corner_radii: vec4f) -> bool {
    return corner_radii.x < 0.0;
}

fn sample_shape(p: vec2f, half_size: vec2f, corner_radii: vec4f, corner_g2: vec4f) -> vec3f {
    if is_ellipse(corner_radii) {
        return sample_ellipse(p, half_size);
    }
    return sample_g2_rounded_box(p, half_size, corner_radii, corner_g2);
}

// SDF for an ellipse
// p: point to sample
// r: radii of the ellipse
fn sample_ellipse(p: vec2f, r: vec2f) -> vec3f {
    if r.x <= 0.0 || r.y <= 0.0 {
        // Return a large value to prevent rendering if radii are invalid
        return vec3f(1.0e6, 0.0, 0.0);
    }
    // Scales the distance to be in pixel units, which is important for anti-aliasing.
    let scaled_length = length(p / r);
    let scale = min(r.x, r.y);
    let gradient = scale * p / (r * r * max(scaled_length, EPS_DISCARD));
    return vec3f((scaled_length - 1.0) * scale, gradient);
}

fn erf(x: f32) -> f32 {
    let a = abs(x);
    var r = 1.0 + (0.278393 + (0.230389 + 0.078108 * a * a) * a) * a;
    r = r * r;
    return sign(x) * (1.0 - 1.0 / (r * r));
}

// Horizontal inset of a corner at `dy` into its band, for a p-norm corner of
// radius `r` and exponent `k`.
fn corner_inset(dy: f32, r: f32, k: f32) -> f32 {
    if dy <= 0.0 {
        return 0.0;
    }
    let y = min(dy, r);
    return r - pow(max(pow(r, k) - pow(y, k), 0.0), 1.0 / k);
}

// Horizontal span of the shape on row `y`.
fn shape_row(y: f32, half_size: vec2f, corner_radii: vec4f, corner_g2: vec4f) -> vec2f {
    if is_ellipse(corner_radii) {
        let t = y / max(half_size.y, EPS_DISCARD);
        let w = half_size.x * sqrt(max(1.0 - t * t, 0.0));
        return vec2f(-w, w);
    }
    let top = y < 0.0;
    let max_radius = min(half_size.x, half_size.y);
    let left_radius = min(select(corner_radii.w, corner_radii.x, top), max_radius);
    let right_radius = min(select(corner_radii.z, corner_radii.y, top), max_radius);
    let left_k = select(corner_g2.w, corner_g2.x, top);
    let right_k = select(corner_g2.z, corner_g2.y, top);
    let ay = abs(y);
    return vec2f(
        -half_size.x + corner_inset(ay - half_size.y + left_radius, left_radius, left_k),
        half_size.x - corner_inset(ay - half_size.y + right_radius, right_radius, right_k),
    );
}

// Coverage of the shape convolved with a Gaussian: exact along x, integrated
// numerically over the rows within three sigma.
fn shadow_coverage(p: vec2f, half_size: vec2f, corner_radii: vec4f, corner_g2: vec4f, sigma: f32) -> f32 {
    let low = max(-half_size.y, p.y - 3.0 * sigma);
    let high = min(half_size.y, p.y + 3.0 * sigma);
    if high <= low {
        return 0.0;
    }
    let step = (high - low) / f32(SHADOW_ROWS);
    let scale = 0.70710678 / sigma;
    var sum = 0.0;
    for (var i = 0; i < SHADOW_ROWS; i++) {
        let y = low + (f32(i) + 0.5) * step;
        let span = shape_row(y, half_size, corner_radii, corner_g2);
        let row = 0.5 * (erf((p.x - span.x) * scale) - erf((p.x - span.y) * scale));
        let dy = (p.y - y) / sigma;
        sum += row * exp(-0.5 * dy * dy);
    }
    return clamp(sum * step * 0.39894228 / sigma, 0.0, 1.0);
}

fn aa_mask(dist: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(-aa, aa, dist);
}

// The solid octagon and its quarter-ellipse ramps share the same device-pixel edges.
// The corner construction is attributed in shape-shadow.LICENSE.
fn fractional_round_rect_coverage(
    point: vec2f, extent: vec2f, corner_radii: vec4f, window_point: vec2f,
) -> f32 {
    if any(extent <= vec2f(0.0)) { return 0.0; }
    let horizontal = max(corner_radii.x + corner_radii.y, corner_radii.z + corner_radii.w);
    let vertical = max(corner_radii.x + corner_radii.w, corner_radii.y + corner_radii.z);
    let fit = min(extent / max(vec2f(horizontal, vertical), vec2f(EPS_DISCARD)), vec2f(1.0));
    let radii = corner_radii * min(fit.x, fit.y);
    let half_extent = extent * 0.5;
    for (var corner = 0u; corner < 4u; corner++) {
        let direction = vec2f(
            select(-1.0, 1.0, corner == 1u || corner == 2u),
            select(-1.0, 1.0, corner >= 2u),
        );
        let neighbors = vec2f(radii[corner ^ 1u], radii[3u - corner]);
        let gap = extent - radii[corner] - neighbors;
        let radius = max(vec2f(radii[corner]) - 0.5 * max(vec2f(0.0625) - gap, vec2f(0.0)), vec2f(EPS_DISCARD));
        let edge = half_extent - point * direction;
        // The coverage triangles share tangent edges on the 1/256-pixel raster grid.
        let tangent = round((edge - radius) * 256.0);
        let inside_x = tangent.x < 0.0 || (tangent.x == 0.0 && direction.x > 0.0);
        let inside_y = tangent.y < 0.0 || (tangent.y == 0.0 && direction.y < 0.0);
        if inside_x && inside_y {
            if dot((edge + 0.5) / radius, vec2f(1.0)) < 0.585786438 { return 0.0; }
            let arc = direction * (radius - edge) / radius;
            // fwidth of the implicit ellipse is the finite difference over the pixel quad.
            let phase = vec2f(1.0) - 2.0 * vec2f(vec2u(window_point) % vec2u(2u));
            let gradient = (2.0 * arc + phase / radius) / radius;
            let width = max(dot(abs(gradient), vec2f(1.0)), EPS_DISCARD);
            return clamp(0.5 - (dot(arc, arc) - 1.0) / width, 0.0, 1.0);
        }
    }
    let edge = half_extent - abs(point);
    return clamp(0.5 + min(edge.x, edge.y), 0.0, 1.0);
}

fn edge_coverage(distance: f32, aa: f32, circular: bool) -> f32 {
    return select(aa_mask(distance, aa), clamp(0.5 - distance, 0.0, 1.0), circular);
}

// Interpolate adjacent eight-bit samples at their texel centers.
// See shape-shadow.LICENSE for the falloff and corner geometry attribution.
fn elevation_transfer(a: f32) -> f32 {
    let position = clamp(a * 128.0 - 0.5, 0.0, 127.0);
    let start = floor(position);
    let distances = 1.0 - min(vec2f(start, start + 1.0), vec2f(127.0)) / 127.0;
    let levels = floor((exp(-4.0 * distances * distances) - 0.018) * 255.0 + 0.5);
    return mix(levels.x, levels.y, position - start) / 255.0;
}

fn elevation_coverage(instance: VertexOutput, p: vec2f, half_size: vec2f) -> f32 {
    let distance = sample_shape(p, half_size, instance.corner_radii, instance.corner_g2).x;
    let outset = instance.border_width;
    let inset = instance.border_color.x * outset;
    if outset <= 0.0 || distance >= outset {
        return 0.0;
    }
    let fan = instance.shadow_corner;
    if fan.x > 0.0 {
        let edge = half_size + outset - abs(p);
        let near = min(edge.x, edge.y);
        if instance.border_color.z == 0.0 && near >= fan.x { return 0.0; }
        let far = max(edge.x, edge.y);
        var ramp = clamp(near / fan.x, 0.0, 1.0);
        if far < fan.x {
            // From the inner corner, project onto the outer edge of its triangle fan.
            let t = 1.0 - ramp;
            let edge_position = fan.x + (far - fan.x) / max(t, 0.000001);
            var vector = mix(vec2f(fan.z), instance.shadow_edge, edge_position / fan.y);
            if edge_position > fan.y {
                vector = mix(instance.shadow_edge, vec2f(0.0, -1.0),
                    (edge_position - fan.y) / max(fan.x - fan.y, 0.000001));
            }
            ramp = 1.0 - t * length(vector);
        }
        return elevation_transfer(clamp(ramp * fan.w, 0.0, 1.0));
    }
    if instance.border_color.z == 0.0 && distance < -inset { return 0.0; }
    let coverage = clamp((outset - distance) / (outset + inset), 0.0, 1.0);
    return elevation_transfer(coverage * instance.border_color.y);
}

fn shadow_alpha(instance: VertexOutput, p: vec2f, half_size: vec2f) -> f32 {
    var coverage: f32;
    if instance.render_mode == MODE_ELEVATION_SHADOW {
        coverage = elevation_coverage(instance, p, half_size);
    } else {
        coverage = shadow_coverage(p, half_size, instance.corner_radii, instance.corner_g2, instance.border_width);
    }
    var alpha = instance.primary_color.a * coverage;
    if instance.ripple_params.z > 0.0 && instance.ripple_params.w > 0.0 {
        let caster = sample_shape(p - instance.ripple_params.xy,
            instance.ripple_params.zw * 0.5, instance.ripple_color, instance.corner_g2);
        let aa = max(0.5 * (abs(caster.y) + abs(caster.z)), EPS_DISCARD);
        alpha *= 1.0 - aa_mask(caster.x, aa);
    }
    return alpha;
}

fn encode_srgb(linear: vec3f) -> vec3f {
    return select(1.055 * pow(linear, vec3f(1.0 / 2.4)) - 0.055, 12.92 * linear, linear <= vec3f(0.0031308));
}

fn decode_srgb(encoded: vec3f) -> vec3f {
    return select(pow((encoded + 0.055) / 1.055, vec3f(2.4)), encoded / 12.92, encoded <= vec3f(0.04045));
}

@fragment
fn fs_srgb_shadow(in: VertexOutput) -> @location(0) vec4f {
    let instance = in;
    let size = instance.size;
    let alpha = shadow_alpha(instance, in.local_pos * size, size * 0.5);
    if alpha <= EPS_DISCARD {
        discard;
    }
    let texel = vec2i(floor(in.clip_position.xy - instance.scene.xy));
    let backdrop = textureLoad(shadow_backdrop, texel, 0);
    let backdrop_weight = backdrop.a * (1.0 - alpha);
    let output_alpha = alpha + backdrop_weight;
    let backdrop_straight = clamp(backdrop.rgb / max(backdrop.a, EPS_DISCARD), vec3f(0.0), vec3f(1.0));
    let backdrop_rgb = select(encode_srgb(backdrop_straight), backdrop_straight, instance.scene.z > 0.0);
    let shadow_rgb = select(encode_srgb(instance.primary_color.rgb), instance.primary_color.rgb,
        instance.render_mode == MODE_ELEVATION_SHADOW);
    let encoded = (shadow_rgb * alpha + backdrop_rgb * backdrop_weight) / output_alpha;
    return vec4f(select(decode_srgb(encoded), encoded, compost_srgb_blend) * output_alpha, output_alpha);
}

// Calculate ripple effect based on distance from ripple center
fn calculate_ripple_mask(dist_to_center: f32, ripple_radius: f32, aa: f32) -> f32 {
    if ripple_radius <= 0.0 {
        return 0.0;
    }

    // Filled circle that expands over time, with a soft edge.
    return 1.0 - smoothstep(ripple_radius - aa, ripple_radius + aa, dist_to_center);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    if in.render_mode == MODE_GRADIENT_BAND {
        let t = dot(in.local_pos + vec2f(0.5), in.ripple_params.xy) + in.ripple_params.z;
        let limits = in.ripple_color.xy;
        let inside = clamp(0.5 * in.size + 0.5 - abs(in.local_pos * in.size), vec2f(0.0), vec2f(1.0));
        let coverage = inside.x * inside.y;
        if t < limits.x || t >= limits.y || coverage <= EPS_DISCARD { discard; }
        let fraction = clamp((t - limits.x) / (limits.y - limits.x), 0.0, 1.0);
        let a = round(vec2f(in.primary_color.a, in.border_color.a) * 255.0) / 255.0;
        let first = vec4f(compost_encode_srgb(in.primary_color.rgb) * a.x, a.x);
        let last = vec4f(compost_encode_srgb(in.border_color.rgb) * a.y, a.y);
        let color = mix(first, last, fraction);
        if compost_srgb_blend { return color * coverage; }
        return coverage * vec4f(compost_decode_srgb(color.rgb / max(color.a, 0.000001)) * color.a, color.a);
    }
    var instance = in;
    let clipped_fill = instance.render_mode == MODE_CLIPPED_FILL;
    let clipped_gradient = instance.render_mode == MODE_CLIPPED_VERTICAL_GRADIENT;
    let clipped_outline = instance.render_mode == MODE_CLIPPED_OUTLINE;
    var mode = instance.render_mode;
    if clipped_fill { mode = MODE_FILL; }
    if clipped_gradient { mode = MODE_VERTICAL_GRADIENT; }
    if clipped_outline { mode = MODE_OUTLINE; }

    let size = instance.size;
    let half_size = size * 0.5;

    let p_normalized = in.local_pos;
    let p_object = p_normalized * size;

    if mode == MODE_SHADOW || mode == MODE_ELEVATION_SHADOW {
        let alpha = shadow_alpha(instance, p_object, half_size);
        if alpha <= EPS_DISCARD {
            discard;
        }
        if mode == MODE_ELEVATION_SHADOW {
            let rgb = select(decode_srgb(instance.primary_color.rgb), instance.primary_color.rgb, compost_srgb_blend);
            return vec4f(rgb * alpha, alpha);
        }
        return compost_scene_color_with_alpha(compost_scene_rgb(instance.primary_color.rgb), alpha);
    }

    instance.primary_color = compost_scene_straight(instance.primary_color);
    instance.border_color = compost_scene_straight(instance.border_color);
    instance.ripple_color = compost_scene_straight(instance.ripple_color);

    if mode == MODE_FRACTIONAL_RECT {
        // Derivative quads are paired from the bottom row of the render target.
        let quad_point = vec2f(in.clip_position.x, in.clip_position.y + instance.scene.w);
        let coverage = fractional_round_rect_coverage(
            p_object, instance.ripple_params.xy, instance.corner_radii, quad_point,
        );
        if coverage <= EPS_DISCARD { discard; }
        return compost_scene_color_with_alpha(instance.primary_color.rgb, instance.primary_color.a) * coverage;
    }

    var shape_sample: vec3f;
    if mode == MODE_SCALED_FILL {
        let local_scale = instance.ripple_params.xy;
        if any(local_scale <= vec2f(0.0)) {
            discard;
        }
        let source_sample = sample_shape(p_object / local_scale, half_size, instance.corner_radii, instance.corner_g2);
        shape_sample = vec3f(source_sample.x, source_sample.yz / local_scale);
    } else {
        shape_sample = sample_shape(p_object, half_size, instance.corner_radii, instance.corner_g2);
    }
    let dist = shape_sample.x;
    // Analytic gradients keep coverage independent of screen derivative-quad alignment.
    let dist_aa = max(0.5 * (abs(shape_sample.y) + abs(shape_sample.z)), EPS_DISCARD);
    let circle = is_ellipse(instance.corner_radii) && size.x == size.y;
    let circular_corners = circle || all(instance.corner_radii == vec4f(0.0)) || (instance.corner_radii.x > 0.0
        && all(instance.corner_radii == vec4f(instance.corner_radii.x)) && all(instance.corner_g2 == vec4f(2.0)));
    let uniform_scale = mode != MODE_SCALED_FILL || all(instance.ripple_params.xy == vec2f(1.0));
    let fill_mask = edge_coverage(dist, dist_aa, circular_corners && uniform_scale);
    if mode == MODE_VERTICAL_GRADIENT {
        var coverage = fill_mask;
        if clipped_gradient {
            coverage *= circular_clip_coverage(in.clip_position.xy, instance.scene, instance.ripple_params.w);
        }
        let top = vec4f(compost_encode_srgb(in.primary_color.rgb) * in.primary_color.a, in.primary_color.a);
        let bottom = vec4f(compost_encode_srgb(in.border_color.rgb) * in.border_color.a, in.border_color.a);
        let color = mix(top, bottom, clamp(p_normalized.y + 0.5, 0.0, 1.0));
        if compost_srgb_blend {
            return color * coverage;
        }
        let alpha = color.a * coverage;
        return vec4f(compost_decode_srgb(color.rgb / max(color.a, 0.000001)) * alpha, alpha);
    }
    let ripple_center = instance.ripple_params.xy;
    let ripple_radius = instance.ripple_params.z;
    let ripple_alpha = instance.ripple_params.w;
    let ripple_bounded = instance.ripple_color.a > 0.5;
    let p_pixel = p_normalized * size;
    let center_pixel = ripple_center * size;
    let dist_to_center_pixel = distance(p_pixel, center_pixel);
    let min_dimension = min(size.x, size.y);
    let dist_norm = dist_to_center_pixel / max(min_dimension, 1.0);
    let delta = p_pixel - center_pixel;
    let aa_ripple = max((abs(delta.x) + abs(delta.y)) / (max(dist_to_center_pixel, EPS_DISCARD) * max(min_dimension, 1.0)), EPS_DISCARD);

    if mode == MODE_FILL || mode == MODE_SCALED_FILL {
        if fill_mask <= EPS_DISCARD {
            discard;
        }
        var coverage = fill_mask;
        if clipped_fill {
            coverage *= circular_clip_coverage(in.clip_position.xy, instance.scene, instance.ripple_params.w);
        }
        return compost_scene_color_with_alpha(instance.primary_color.rgb, instance.primary_color.a) * coverage;
    } else if mode == MODE_OUTLINE {
        if instance.border_width <= 0.0 {
            discard;
        }
        var mask = fill_mask - edge_coverage(dist + instance.border_width, dist_aa, circular_corners);
        if clipped_outline {
            mask *= circular_clip_coverage(in.clip_position.xy, instance.scene, instance.ripple_params.w);
        }
        if mask <= EPS_DISCARD {
            discard;
        }
        return compost_scene_color_with_alpha(instance.primary_color.rgb, instance.primary_color.a) * mask;
    } else if mode == MODE_RIPPLE_FILL || mode == MODE_RIPPLE_OUTLINE || mode == MODE_RIPPLE_FILLED_OUTLINE {
        let paint = compost_scene_color_with_alpha(instance.primary_color.rgb, instance.primary_color.a);
        var base = paint * fill_mask;
        if mode != MODE_RIPPLE_FILL {
            if mode == MODE_RIPPLE_OUTLINE && instance.border_width <= 0.0 { discard; }
            let inner = edge_coverage(dist + instance.border_width, dist_aa, circular_corners);
            let ring = max(0.0, fill_mask - inner);
            if mode == MODE_RIPPLE_OUTLINE {
                base = paint * ring;
            } else {
                let border = compost_scene_color_with_alpha(instance.border_color.rgb, instance.border_color.a);
                base = paint * min(inner, fill_mask) + border * ring;
            }
        }

        let ripple_mask = calculate_ripple_mask(dist_norm, ripple_radius, aa_ripple);
        let bounded_mask = select(1.0, fill_mask, ripple_bounded);
        let ripple = compost_scene_color_with_alpha(instance.ripple_color.rgb, ripple_alpha)
            * ripple_mask * bounded_mask;
        let result = ripple + base * (1.0 - ripple.a);
        if result.a <= EPS_DISCARD { discard; }
        return result;
    }
    return vec4f(0.0);
}
