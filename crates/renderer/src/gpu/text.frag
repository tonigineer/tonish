#version 300 es

precision highp float;

// highp, as for the image, so that each pixel's coverage arrives as the
// font made it, and the GPU draws what the CPU draws.
uniform highp sampler2D u_coverage;
uniform vec4 u_rect;
uniform vec2 u_size;
// Straight alpha, as the shapes' colours.
uniform vec4 u_color;
uniform float u_scale;
// The window the text shows in, as for the shapes.
uniform vec4 u_window;
uniform vec4 u_fade;
// Where the scene's origin is in the framebuffer, physical pixels, which
// u_rect has added already.
uniform vec2 u_origin;

out vec4 o_color;

// Window::coverage in shapes/clip.rs, which shape.frag and bitmap.frag have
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

void main() {
    // The CPU's rows run top to bottom, OpenGL's bottom to top.
    ivec2 at = ivec2(int(gl_FragCoord.x), int(u_size.y - gl_FragCoord.y)) - ivec2(u_rect.xy);
    vec2 p = (vec2(gl_FragCoord.x, u_size.y - gl_FragCoord.y) - u_origin) / u_scale;
    float alpha = texelFetch(u_coverage, at, 0).r * u_color.a
        * window_coverage(p, u_window, u_fade, u_scale);
    o_color = vec4(u_color.rgb * alpha, alpha);
}
