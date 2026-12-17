#version 300 es

// One instance per shape. The quad covers its box, padded by half the
// outline and by the pixel the antialiased fringe reaches past the edge, as
// the CPU rasteriser pads its bounds, but for the pixels a later shape
// covers whole: a ring of eight triangles round them, as a strip of ten
// vertices, outer and inner corners in turn, round and back to the first.
// Neighbouring triangles share each edge whole, endpoints included, since
// only then does OpenGL ES 3.0 (§3.6.1) draw a pixel on the edge exactly
// once, and a translucent shape blended twice there would show the seam.

layout(location = 0) in vec4 a_box;   // centre and half size, logical pixels
layout(location = 1) in vec4 a_radii; // top left, top right, bottom right, bottom left
layout(location = 2) in vec4 a_cut;   // the circle cut out, centre and radius; outline width
layout(location = 3) in vec4 a_color; // straight alpha
layout(location = 4) in vec4 a_melt;  // the edge's normal and offset, the corners' radius; radius < 0: none
layout(location = 5) in vec4 a_clip;  // the melted shape's clip, as its corners
layout(location = 6) in vec4 a_wave;  // waves on the edge: centre, amplitude, reach; how far the meniscus's tips are rounded off
layout(location = 7) in vec4 a_meniscus; // its foot, head, rise, below 0 for two drops and 0 for none, and lean
layout(location = 8) in vec4 a_more;  // its circles' spread, radii and turn
layout(location = 9) in vec4 a_bulge; // the bulge's centre and height
layout(location = 10) in vec4 a_window; // the window's corners
layout(location = 11) in vec4 a_fade;   // its edges' fades: left, top, right, bottom
layout(location = 12) in vec4 a_sweep;  // the shape's part kept: pivot, from, turn; turn < 0: all
layout(location = 13) in vec4 a_shadow; // how far it is moved, how wide its edge fades, and the form it gives in
layout(location = 14) in vec4 a_hidden; // framebuffer pixels a later shape covers, as corners; none if not right of left
layout(location = 15) in vec4 a_give;   // how the box gives: drawn, swing, sag, and how far in it is

uniform vec2 u_size; // the framebuffer, physical pixels
uniform float u_scale;
// Where the scene's origin is in the framebuffer, physical pixels.
uniform vec2 u_origin;

flat out vec4 v_box;
flat out vec4 v_radii;
flat out vec4 v_cut;
flat out vec4 v_color;
flat out vec4 v_melt;
flat out vec4 v_clip;
flat out vec4 v_wave;
flat out vec4 v_meniscus;
flat out vec4 v_more;
flat out vec4 v_bulge;
flat out vec4 v_window;
flat out vec4 v_fade;
flat out vec4 v_sweep;
flat out vec4 v_shadow;
flat out vec4 v_give;

void main() {
    // The corners come from the vertex index, so the quad needs no vertex
    // buffer of its own: round it from the top left, clockwise on the
    // screen.
    int k = (gl_VertexID >> 1) & 3;
    vec2 corner = vec2(k == 1 || k == 2 ? 1.0 : -1.0, k >= 2 ? 1.0 : -1.0);
    // A melted shape reaches into its edge's side as far as its clip, past
    // its box.
    vec2 centre = a_melt.w < 0.0 ? a_box.xy : (a_clip.xy + a_clip.zw) * 0.5;
    vec2 half_size = a_melt.w < 0.0 ? a_box.zw : (a_clip.zw - a_clip.xy) * 0.5;
    // A shadow's fade reaches half its width past its moved edge, so its
    // quad is its shape's, moved, and grown by that.
    vec2 reach = half_size + a_cut.w * 0.5 + a_shadow.z * 0.5 + 1.0 / u_scale;
    // Nothing shows outside the window but its antialiased fringe, so the
    // quad stops there, as the CPU rasteriser's bounds do.
    vec2 w0 = a_window.xy - 1.0 / u_scale, w1 = a_window.zw + 1.0 / u_scale;
    vec2 lo = clamp(centre + a_shadow.xy - reach, w0, w1) * u_scale + u_origin;
    vec2 hi = clamp(centre + a_shadow.xy + reach, w0, w1) * u_scale + u_origin;
    vec2 outer = mix(lo, hi, corner * 0.5 + 0.5);
    // Without hidden pixels the inner corners meet in the middle, and the
    // ring covers the whole quad. They lie on whole pixels, so that no
    // pixel's centre is on the ring's inner edge.
    bool hides = a_hidden.z > a_hidden.x && a_hidden.w > a_hidden.y;
    vec2 inner = hides
        ? clamp(mix(a_hidden.xy, a_hidden.zw, corner * 0.5 + 0.5), lo, hi)
        : (lo + hi) * 0.5;
    vec2 ndc = ((gl_VertexID & 1) == 0 ? outer : inner) / u_size * 2.0 - 1.0;
    // Logical y grows downwards, OpenGL's upwards.
    gl_Position = vec4(ndc.x, -ndc.y, 0.0, 1.0);
    v_box = a_box;
    v_radii = a_radii;
    v_cut = a_cut;
    v_color = a_color;
    v_melt = a_melt;
    v_clip = a_clip;
    v_wave = a_wave;
    v_meniscus = a_meniscus;
    v_more = a_more;
    v_bulge = a_bulge;
    v_window = a_window;
    v_fade = a_fade;
    v_sweep = a_sweep;
    v_shadow = a_shadow;
    v_give = a_give;
}
