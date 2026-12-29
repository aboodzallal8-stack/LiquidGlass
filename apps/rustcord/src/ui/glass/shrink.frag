// One step down the blur chain: 4 bilinear taps, each between 4 pixels.
uniform sampler2D u_back;
uniform vec2 u_size;
uniform vec2 u_texel;
out vec4 o_color;

void main() {
    vec2 uv = gl_FragCoord.xy / u_size;
    vec2 d = u_texel * 0.9;
    o_color = (textureLod(u_back, uv + d, 0.0) + textureLod(u_back, uv - d, 0.0)
        + textureLod(u_back, uv + vec2(d.x, -d.y), 0.0) + textureLod(u_back, uv + vec2(-d.x, d.y), 0.0)) * 0.25;
}
