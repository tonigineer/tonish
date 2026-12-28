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
flat in vec4 v_meniscus;
flat in vec4 v_more;
flat in vec4 v_bulge;
flat in vec4 v_window;
flat in vec4 v_fade;
flat in vec4 v_sweep;
flat in vec4 v_shadow;
flat in vec4 v_give;

uniform vec2 u_size;
uniform float u_scale;
uniform vec2 u_origin;
// The gradient of the shapes of this draw call, as Gradient in
// shapes/across.rs has it: the colour at the axis's end, and the axis's two
// ends. Ends that are one point for none.
uniform vec4 u_to;
uniform vec4 u_axis;

out vec4 o_color;

// Wave::WIDTH and Bulge::SPREAD in shapes/sdf.rs.
const float WAVE_WIDTH = 22.0;
const float BULGE_SPREAD = 20.0;
// TAPER in shapes/sdf.rs.
const float TAPER = 24.0;
// Give::CLEAR and Give::LEAST in shapes/sdf.rs.
const float CLEAR = 0.1;
const float LEAST = 1e-3;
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

// surface in shapes/sdf.rs: how high the edge's waves and its bulge stand at
// s along it, and the slope there.
vec2 surface(float s) {
    // 0 for none, as the instance packs them; either may be negative.
    if (v_wave.y == 0.0 && v_bulge.y == 0.0) {
        return vec2(0.0);
    }
    vec2 t = taper(s);
    float b = (s - v_bulge.x) / BULGE_SPREAD;
    float h = v_bulge.y * exp(-b * b);
    float slope = h * -2.0 * b / BULGE_SPREAD;
    if (v_wave.y != 0.0) {
        vec2 u = (s - v_wave.x + vec2(v_wave.z, -v_wave.z)) / WAVE_WIDTH;
        vec2 crests = v_wave.y * exp(-u * u);
        h += crests.x + crests.y;
        slope += dot(crests, u) * -2.0 / WAVE_WIDTH;
    }
    return vec2(h * t.x, slope * t.x + h * t.y);
}

// edge_distance in shapes/sdf.rs: how far p, s along the edge, is out of the
// edge's side, whose waves and bulge h has, divided by the length of the
// slope's normal.
float edge_distance(vec2 p, float s, vec2 h) {
    float e = dot(v_melt.xy, p) - v_melt.z;
    return edge_end(s, (e - h.x) / sqrt(1.0 + h.y * h.y));
}

// ellipse in shapes/sdf.rs.
float ellipse(vec2 p, vec2 radii, float lean, float runs) {
    vec2 q = p / radii;
    float r = max(length(q), 1e-6);
    vec2 g = q / (r * radii) * vec2(runs, 1.0);
    return (r - 1.0) / max(length(vec2(g.x, g.y - g.x * lean)), 1e-6);
}

// Meniscus::join in shapes/sdf.rs: base with the liquid between the edge and
// the box added, at s along the edge and v out of it. The rise is below 0 for
// a parted bridge's two drops.
float meniscus(float base, float s, float v, float height, float middle) {
    float rise = abs(v_meniscus.z);
    float spread = v_more.x, turn = v_more.w;
    vec2 radii = v_more.yz;
    float past = v - middle;
    bool parted = v_meniscus.z < 0.0;
    bool far = parted && v > rise * 0.5;
    float lean = far ? -v_meniscus.w : v_meniscus.w;
    v = far ? rise - v : v;
    float at = (far ? v_meniscus.y : v_meniscus.x) + lean * clamp(v, 0.0, rise);
    float reach = parted ? rise * 0.5 : rise;
    v = far ? v : v - height * (1.0 - clamp(v / reach, 0.0, 1.0));
    lean = s < at ? -lean : lean;
    float x = abs(s - at), tip = v_wave.w;
    float off = parted ? length(vec2(x, tip)) : x;
    float runs = parted && off > 1e-6 ? x / off : 1.0;
    vec2 q = vec2(off - spread, v - radii.y);
    vec2 g = q / (radii * radii);
    float d = 1e9;
    if (q.x <= 0.0 && g.y <= (turn + 1e-4) * length(g)) {
        d = -ellipse(q, radii, lean, runs);
    }
    if (parted) {
        float across = clamp((spread - tip) / radii.x, 0.0, 1.0);
        float height = radii.y * (1.0 - sqrt(1.0 - across * across));
        d = min(d, length(vec2(x, v - height)));
    }
    return min(base, max(d, past));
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

// Form::bends in shapes/sdf.rs, in the order of Form::ALL.
const mat3x4 FORMS[5] = mat3x4[5](
    mat3x4(0.0, 1.3, 0.0, -0.3, 0.0, 0.39, 0.0, -0.09, -0.35, 0.0, 0.0, 0.0),
    mat3x4(0.0, 0.3, 1.0, -0.1, -0.7, 0.0, 0.0, -0.2, -0.25, 0.45, 0.15, 1.5),
    mat3x4(0.5, 0.0, 0.0, 0.35, -0.5, 0.0, 0.0, -0.35, 0.9, 0.9, 0.1, 0.8),
    mat3x4(0.0, 0.9, 0.3, -0.1, -0.25, 0.0, 0.0, -0.1, -0.35, 0.65, -0.1, 0.0),
    mat3x4(0.0, 0.7, 0.3, 0.1, -0.15, 0.0, 0.0, -0.4, 0.25, 0.25, -0.55, 0.0)
);

// smooth in shapes/sdf.rs.
float smooth_step(float t) {
    t = clamp(t, 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// Give::trails in shapes/sdf.rs, for a box with a tail, in one direction.
float trail(float by, float tail, float on, float aside) {
    float front = smooth_step(on * sign(by) * 0.5 + 0.5);
    float q = 1.0 - aside * aside;
    return by * (tail * q * q * (1.0 - front) + aside * aside * front);
}

// Give::before in shapes/sdf.rs: where p was before the box gave.
vec2 given(vec2 p) {
    bool level = abs(v_melt.y) > 0.5;
    vec2 half_size = max(v_box.zw + v_give.w, LEAST);
    vec2 c = p - v_box.xy;
    vec2 at = level ? vec2(c.x, c.y * v_melt.y) : vec2(c.y, c.x * v_melt.x);
    vec2 h = level ? half_size : half_size.yx;
    float middle = dot(v_melt.xy, v_box.xy) - v_melt.z - v_give.w;
    // 30 is Give::ROOT in shapes/sdf.rs.
    float root = max(middle - h.y - abs(v_give.x), 30.0);
    float gives = smooth_step((middle + at.y) / root);
    float a = clamp(at.x / h.x, -1.0, 1.0);
    float q = 1.0 - a * a;
    vec4 bends = vec4(q, q * q, q * q * q, 1.0);
    float w = clamp(at.y / h.y * 0.5 + 0.5, 0.0, 1.0);
    float near = 1.0 - smooth_step(w);
    mat3x4 form = FORMS[int(v_shadow.w)];
    float away = v_give.x * mix(dot(form[1], bends), dot(form[0], bends), near);
    float ends = dot(form[2].xyz, vec3(near, 1.0 - near, 4.0 * w * (1.0 - w)));
    float wide = -a * (1.5 - 0.5 * a * a) * v_give.x * ends;
    vec2 uv = c / half_size;
    vec2 moved;
    float tail = form[2].w;
    if (tail <= 0.0) {
        float low = clamp(uv.y * 0.5 + 0.5, 0.0, 1.2);
        float end = clamp(uv.x, -1.2, 1.2);
        moved = vec2(v_give.y * low * low, v_give.z * end * end);
    } else {
        uv = clamp(uv, -1.0, 1.0);
        moved = vec2(trail(v_give.y, tail, uv.x, uv.y), trail(v_give.z, tail, uv.y, uv.x));
    }
    moved += level ? vec2(wide, away * v_melt.y) : vec2(away * v_melt.x, wide);
    moved *= gives;
    float toward = -dot(v_melt.xy, moved);
    moved += v_melt.xy * max(toward - (1.0 - CLEAR) * max(middle + at.y, 0.0), 0.0);
    return p + moved;
}

// Sdf::distance in shapes/sdf.rs is the same function, which the tests hold
// against every shape's own distance. A change here needs the same change
// there. Not named distance, which is a built-in that Mesa, unlike NVIDIA,
// refuses to have redefined.
float signed_distance(vec2 at) {
    vec2 p = v_melt.w >= 0.0 && v_give.xyz != vec3(0.0) ? given(at) : at;
    float d = rounded_box(v_box.xy, v_box.zw, v_radii, p);
    if (v_melt.w >= 0.0) {
        // melted in shapes/sdf.rs: the round union with the edge's side, or
        // the plain one and the liquid between the two, then the clip.
        float s = abs(v_melt.y) > 0.5 ? p.x : p.y;
        vec2 h = surface(s);
        d = round_union(edge_distance(p, s, h), d, v_meniscus.z != 0.0 ? 0.0 : v_melt.w);
        if (v_meniscus.z != 0.0) {
            float v = dot(v_melt.xy, p) - v_melt.z;
            float middle = dot(v_melt.xy, v_box.xy) - v_melt.z;
            d = meniscus(d, s, v, h.x, middle);
        }
        vec2 clip_center = (v_clip.xy + v_clip.zw) * 0.5;
        vec2 clip_half = (v_clip.zw - v_clip.xy) * 0.5;
        d = max(d, rounded_box(clip_center, clip_half, vec4(0.0), at));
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
    // Gradient::at in shapes/across.rs.
    vec4 color = v_color;
    vec2 axis = u_axis.zw - u_axis.xy;
    float len = dot(axis, axis);
    if (len > 0.0) {
        color = mix(v_color, u_to, clamp(dot(p - u_axis.xy, axis) / len, 0.0, 1.0));
    }
    float alpha = coverage(signed_distance(p - v_shadow.xy)) * color.a
        * window_coverage(p, v_window, v_fade, u_scale);
    // Premultiplied, as the blend function and the compositor expect.
    o_color = vec4(color.rgb * alpha, alpha);
}
