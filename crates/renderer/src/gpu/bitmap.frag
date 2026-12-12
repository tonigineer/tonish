#version 300 es

precision highp float;

// Straight RGBA, as a Pixmap keeps it, which main premultiplies. It is read
// one texel to a physical pixel and never filtered, as the CPU copies it.
uniform highp sampler2D u_pixels;
uniform vec4 u_rect;
uniform vec2 u_size;
uniform float u_opacity;
uniform float u_scale;
uniform vec4 u_window;
uniform vec4 u_fade;
// Where the scene's origin is in the framebuffer, physical pixels, which
// u_rect has added already.
uniform vec2 u_origin;

out vec4 o_color;

// Window::coverage in shapes/clip.rs, which shape.frag and text.frag have
// too. A change here needs the same change in all of them.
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
    ivec2 at = ivec2(int(gl_FragCoord.x), int(u_size.y - gl_FragCoord.y)) - ivec2(u_rect.xy);
    vec2 p = (vec2(gl_FragCoord.x, u_size.y - gl_FragCoord.y) - u_origin) / u_scale;
    vec4 c = texelFetch(u_pixels, at, 0);
    float alpha = c.a * u_opacity * window_coverage(p, u_window, u_fade, u_scale);
    o_color = vec4(c.rgb * alpha, alpha);
}
