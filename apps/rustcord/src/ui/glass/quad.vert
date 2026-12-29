// A quad over the pixels `u_quad` (min, max; y down) of a target `u_size` big.
uniform vec4 u_quad;
uniform vec2 u_size;

void main() {
    vec2 at = mix(u_quad.xy, u_quad.zw, vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)));
    gl_Position = vec4(at.x / u_size.x * 2.0 - 1.0, 1.0 - at.y / u_size.y * 2.0, 0.0, 1.0);
}
