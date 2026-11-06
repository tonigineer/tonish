#version 300 es

// The physical pixels the coverage covers, rows from the top as the CPU
// counts them: its first one's corner and its size.
uniform vec4 u_rect;
uniform vec2 u_size;

// Two triangles over the coverage, from the vertex index alone.
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    vec2 px = u_rect.xy + corner * u_rect.zw;
    gl_Position = vec4(px.x / u_size.x * 2.0 - 1.0, 1.0 - px.y / u_size.y * 2.0, 0.0, 1.0);
}
