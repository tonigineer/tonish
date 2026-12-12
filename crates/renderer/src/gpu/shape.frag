#version 300 es

// highp, because positions reach thousands of pixels, where mediump would
// round them to whole pixels.
precision highp float;

flat in vec4 v_box;
flat in vec4 v_radii;
flat in vec4 v_cut;
flat in vec4 v_color;
flat in vec4 v_melt;
flat in vec4 v_clip;
flat in vec4 v_wave;
flat in vec4 v_neck;
flat in vec4 v_more;
flat in vec4 v_bulge;
flat in vec4 v_window;
flat in vec4 v_fade;
flat in vec4 v_sweep;
flat in vec4 v_shadow;

uniform vec2 u_size;
uniform float u_scale;
uniform vec2 u_origin;

out vec4 o_color;

// Wave::WIDTH and Bulge::SPREAD in shapes/sdf.rs.
const float WAVE_WIDTH = 9.0;
const float BULGE_SPREAD = 20.0;
// TAPER in shapes/sdf.rs.
const float TAPER = 24.0;
const float PI = 3.14159265358979;

// taper in shapes/sdf.rs: 0 at the extent's ends, 1 from TAPER in, and its
// slope.
vec2 taper(float s) {
    float u = clamp((s - v_bulge.z) / TAPER, 0.0, 1.0);
    float v = clamp((v_bulge.w - s) / TAPER, 0.0, 1.0);
    float su = u * u * (3.0 - 2.0 * u);
    float sv = v * v * (3.0 - 2.0 * v);
    float du = 6.0 * u * (1.0 - u) / TAPER;
    float dv = 6.0 * v * (1.0 - v) / TAPER;
    return vec2(su * sv, du * sv - su * dv);
}

// The side ends at the extent's ends, square, as a box does.
float edge_end(float s, float across) {
    float along = max(v_bulge.z - s, s - v_bulge.w);
    return along > 0.0 && across > 0.0 ? length(vec2(along, across)) : max(along, across);
}

// edge_distance in shapes/sdf.rs: how far p is out of the edge's side, its
// waves and bulge included, divided by the length of the slope's normal.
float edge_distance(vec2 p) {
    float e = dot(v_melt.xy, p) - v_melt.z;
    float s = abs(v_melt.y) > 0.5 ? p.x : p.y;
    // 0 for none, as the instance packs them; either may be negative.
    if (v_wave.y == 0.0 && v_bulge.y == 0.0) {
        return edge_end(s, e);
    }
    vec2 t = taper(s);
    float b = (s - v_bulge.x) / BULGE_SPREAD;
    float hb = v_bulge.y * exp(-b * b);
    float sb = hb * -2.0 * b / BULGE_SPREAD;
    if (v_wave.y == 0.0) {
        float slope = sb * t.x + hb * t.y;
        return edge_end(s, (e - hb * t.x) / sqrt(1.0 + slope * slope));
    }
    float r = s - v_wave.x;
    float u = (abs(r) - v_wave.z) / WAVE_WIDTH;
    float h = v_wave.y * exp(-u * u);
    float slope = h * -2.0 * u / WAVE_WIDTH;
    slope = (slope * sign(r) + sb) * t.x + (h + hb) * t.y;
    return edge_end(s, (e - (h + hb) * t.x) / sqrt(1.0 + slope * slope));
}

// Neck::point in shapes/sdf.rs: t of the way up the curve square to the
// edge, whose normal is v_melt.xy, at both its ends.
vec2 neck_point(float t) {
    vec2 n = v_melt.xy;
    vec2 d = v_neck.zw - v_neck.xy;
    float rise = dot(d, n);
    vec2 w = d - n * rise;
    return v_neck.xy + n * rise * t + w * (t * t * (3.0 - 2.0 * t));
}

// segment in shapes/sdf.rs.
float segment(vec2 p, vec2 a, vec2 b) {
    vec2 ab = b - a;
    float l2 = dot(ab, ab);
    float t = l2 > 0.0 ? clamp(dot(p - a, ab) / l2, 0.0, 1.0) : 0.0;
    return length(p - a - ab * t);
}

// Neck::distance in shapes/sdf.rs.
float neck_distance(vec2 p) {
    float short_ = clamp(v_more.y, 0.0, 0.5);
    vec2 a = neck_point(short_), b = neck_point(0.5), c = neck_point(1.0 - short_);
    return min(segment(p, a, b), segment(p, b, c)) - v_more.x;
}

// round_union in shapes/sdf.rs.
float round_union(float a, float b, float r) {
    return max(r, min(a, b)) - length(max(vec2(r - a, r - b), 0.0));
}

// rounded_box in shapes/sdf.rs.
float rounded_box(vec2 center, vec2 half_size, vec4 radii, vec2 p) {
    vec2 c = p - center;
    // The corner's own radius; y grows downwards, so a positive c.y is the
    // bottom half.
    float r = c.x > 0.0 ? (c.y > 0.0 ? radii.z : radii.y)
                        : (c.y > 0.0 ? radii.w : radii.x);
    vec2 q = abs(c) - half_size + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

// Sweep::folded in shapes/sdf.rs: p along the sweep's middle and to a side
// of it, folded across it.
vec2 folded(vec2 p) {
    float mid = v_sweep.z + v_sweep.w * 0.5;
    vec2 q = p - v_sweep.xy;
    return vec2(q.x * cos(mid) + q.y * sin(mid), abs(q.y * cos(mid) - q.x * sin(mid)));
}

// swept in shapes/sdf.rs: d, an outline's, kept within the sweep about its
// pivot, and ended round.
float swept(float d, vec2 p) {
    vec2 end = vec2(cos(v_sweep.w * 0.5), sin(v_sweep.w * 0.5));
    vec2 q = folded(p);
    if (end.x * q.y < end.y * q.x) {
        return d;
    }
    return length(q - v_radii.x * end) - v_cut.w * 0.5;
}

// wedge in shapes/sdf.rs: d kept within the sweep, between straight sides
// from its pivot.
float wedge(float d, vec2 p) {
    vec2 end = vec2(cos(v_sweep.w * 0.5), sin(v_sweep.w * 0.5));
    vec2 q = folded(p);
    float side = q.y * end.x - q.x * end.y;
    if (dot(q, end) < 0.0) {
        return max(d, side < 0.0 ? -length(q) : length(q));
    }
    return max(d, side);
}

// Sdf::distance in shapes/sdf.rs is the same function, which the tests hold
// against every shape's own distance. A change here needs the same change
// there. Not named distance, which is a built-in that Mesa, unlike NVIDIA,
// refuses to have redefined.
float signed_distance(vec2 p) {
    float d = rounded_box(v_box.xy, v_box.zw, v_radii, p);
    if (v_melt.w >= 0.0) {
        // The round union with the edge's side, then the neck, which blends
        // no wider than the distance to the edge's nearer end, as room in
        // shapes/sdf.rs does, then the clip.
        float e = edge_distance(p);
        float s = abs(v_melt.y) > 0.5 ? p.x : p.y;
        float room = max(min(s - v_bulge.z, v_bulge.w - s), 0.0);
        d = round_union(e, d, v_melt.w);
        if (v_more.w > 0.5) {
            d = round_union(d, neck_distance(p), min(v_more.z, room));
        }
        vec2 clip_center = (v_clip.xy + v_clip.zw) * 0.5;
        vec2 clip_half = (v_clip.zw - v_clip.xy) * 0.5;
        d = max(d, rounded_box(clip_center, clip_half, vec4(0.0), p));
    }
    d = v_cut.z > 0.0 ? max(d, v_cut.z - length(p - v_cut.xy)) : d;
    d = v_cut.w > 0.0 ? abs(d) - v_cut.w * 0.5 : d;
    if (v_sweep.w < 0.0 || v_sweep.w >= 2.0 * PI) {
        return d;
    }
    return v_cut.w > 0.0 ? swept(d, p) : wedge(d, p);
}

// Window::coverage in shapes/clip.rs, which text.frag and bitmap.frag have
// too: the share of the coverage at p that the window shows. A change here
// needs the same change in all three.
float window_edge(float d, float fade, float scale) {
    if (fade > 0.0) {
        float t = clamp(d / fade, 0.0, 1.0);
        return t * t * (3.0 - 2.0 * t);
    }
    return clamp(0.5 + d * scale, 0.0, 1.0);
}

float window_coverage(vec2 p, vec4 window, vec4 fade, float scale) {
    return window_edge(p.x - window.x, fade.x, scale)
        * window_edge(p.y - window.y, fade.y, scale)
        * window_edge(window.z - p.x, fade.z, scale)
        * window_edge(window.w - p.y, fade.w, scale);
}

// The same function as coverage in shapes/sdf.rs, which the CPU rasteriser
// covers a pixel with: a ramp one physical pixel wide, or across a soft
// edge a smoothstep, written out rather than GLSL's smoothstep, so that it
// is computed as the CPU computes it.
float coverage(float d) {
    float soft = v_shadow.z;
    if (soft > 0.0) {
        float t = clamp(d / soft + 0.5, 0.0, 1.0);
        return 1.0 - t * t * (3.0 - 2.0 * t);
    }
    return clamp(0.5 - d * u_scale, 0.0, 1.0);
}

void main() {
    // From the pixel's centre rather than an interpolated position, so that
    // the point is exactly the one the CPU rasteriser samples.
    vec2 p = (vec2(gl_FragCoord.x, u_size.y - gl_FragCoord.y) - u_origin) / u_scale;
    // Sdf::shift moves the point the shape is measured at, not the window.
    float alpha = coverage(signed_distance(p - v_shadow.xy)) * v_color.a
        * window_coverage(p, v_window, v_fade, u_scale);
    // Premultiplied, as the blend function and the compositor expect.
    o_color = vec4(v_color.rgb * alpha, alpha);
}
