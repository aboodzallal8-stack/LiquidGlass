// A piece of glass: what lies behind it blurred, bent at its edges and
// tinted, and the light on it. Lengths are points until multiplied by u_ppp.
uniform sampler2D u_back;
uniform vec2 u_size;
uniform float u_ppp;
uniform float u_time;
// The pointer (pixels) and how strongly its light shows.
uniform vec3 u_pointer;
// How loud the microphone is, 0 to 1.
uniform float u_level;
// Pixels of u_back's first level for one of the window's.
uniform float u_scale;
// The levels u_back has.
uniform float u_levels;
// See `Pane::uniforms`.
uniform vec4 u[10];
out vec4 o_color;

#define RECT u[0]
#define RADII u[1]
#define TINT u[2]
#define TINT2 u[3]
#define GRADIENT u[4].xy
#define LIGHT u[4].zw
#define BLUR u[5].x
#define BRIGHTNESS u[5].y
#define SATURATION u[5].z
#define PRESENCE u[5].w
#define REFLECTION u[6].x
#define BORDER u[6].y
#define REFRACTION u[6].z
#define DISPERSION u[6].w
#define GLOW u[7]
#define GLOW_SIZE u[8].x
#define FOLLOWS u[8].y
#define GLEAMS u[8].z
#define FILM u[8].w
#define PULSE u[9].x
#define BEVEL u[9].y
#define GLOSS u[9].z
#define RAINBOW u[9].w

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

// How far p is outside a box with round corners (nw, ne, sw, se).
float outside(vec2 p, vec2 half_size, vec4 radii) {
    vec2 side = p.x > 0.0 ? radii.yw : radii.xz;
    float r = p.y > 0.0 ? side.y : side.x;
    vec2 q = abs(p) - half_size + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

vec3 behind(vec2 px, float lod) {
    vec2 uv = vec2(px.x, u_size.y - px.y) / u_size;
    // A tent of 9 taps: a small level alone would show its pixels.
    vec2 d = exp2(lod) / (u_size * u_scale);
    vec3 c = textureLod(u_back, uv, lod).rgb * 4.0;
    c += (textureLod(u_back, uv + vec2(d.x, 0.0), lod).rgb + textureLod(u_back, uv - vec2(d.x, 0.0), lod).rgb
        + textureLod(u_back, uv + vec2(0.0, d.y), lod).rgb + textureLod(u_back, uv - vec2(0.0, d.y), lod).rgb) * 2.0;
    c += textureLod(u_back, uv + d, lod).rgb + textureLod(u_back, uv - d, lod).rgb
        + textureLod(u_back, uv + vec2(d.x, -d.y), lod).rgb + textureLod(u_back, uv + vec2(-d.x, d.y), lod).rgb;
    return c / 16.0;
}

void main() {
    vec2 px = vec2(gl_FragCoord.x, u_size.y - gl_FragCoord.y);
    vec2 half_size = RECT.zw * 0.5 * u_ppp;
    vec2 p = px - (RECT.xy * u_ppp + half_size);
    vec4 radii = RADII * u_ppp;
    float d = outside(p, half_size, radii);
    float cover = clamp(0.5 - d, 0.0, 1.0);

    vec3 glow_color = GLOW.rgb;
    vec3 spectrum = vec3(0.0);
    if (RAINBOW > 0.0) {
        float along = dot(px, vec2(0.6, 0.8)) / (520.0 * u_ppp) - u_time * 0.10;
        spectrum = clamp(abs(fract(along + vec3(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0) - 1.0, 0.0, 1.0);
        glow_color = mix(glow_color, spectrum, RAINBOW);
    }
    float glow = GLOW.a;
    if (PULSE > 1.5) {
        glow *= u_level;
    } else if (PULSE > 0.5) {
        glow *= 0.72 + 0.28 * sin(u_time * 7.0);
    }
    float glow_size = max(GLOW_SIZE * u_ppp, 0.001);
    // The light around it, which also lies under its smooth edge.
    float a = min(glow * 0.55 * exp(-max(d, 0.0) / (glow_size * 0.4)), 1.0) * PRESENCE * (1.0 - cover);
    vec4 around = vec4(glow_color * a, a * 0.5);
    if (cover <= 0.0) {
        o_color = around;
        return;
    }

    float depth = max(-d, 0.0);
    float bevel = max(BEVEL * u_ppp, 0.001);
    // 1 at the edge, 0 where the glass is flat.
    float edge = clamp(1.0 - depth / bevel, 0.0, 1.0);
    vec2 n = vec2(0.0);
    if (edge > 0.0) {
        n = vec2(outside(p + vec2(1.0, 0.0), half_size, radii), outside(p + vec2(0.0, 1.0), half_size, radii)) - d;
        n /= max(length(n), 0.001);
    }

    vec3 light = vec3(0.0);
    float rim = exp(-depth / (0.9 * u_ppp));
    float front = max(dot(n, LIGHT), 0.0);
    float back = max(dot(n, -LIGHT), 0.0);
    light += rim * (0.30 * BORDER + REFLECTION * (0.75 * front * front + 0.42 * back * back * back));
    light += edge * edge * edge * REFLECTION * (0.13 * front + 0.05 * back);
    // The sky on the upper part.
    float from_top = p.y + half_size.y;
    light += REFLECTION * 0.055 * smoothstep(min(half_size.y * 1.1, 90.0 * u_ppp), 0.0, from_top);
    if (GLOSS > 0.0) {
        // A shine that ends in a curve, as on a drop.
        float tall = min(half_size.y * 2.0, 210.0 * u_ppp);
        float across = p.x / max(half_size.x, 1.0);
        float end = tall * (0.50 - 0.16 * across * across);
        light += GLOSS * REFLECTION * 0.15 * (0.35 + 0.65 * from_top / end) * smoothstep(1.0 * u_ppp, -1.0 * u_ppp, from_top - end) * smoothstep(0.0, 2.5 * u_ppp, depth);
        // And the light it gathers at the far side.
        light += GLOSS * REFLECTION * 0.20 * edge * edge * back;
    }
    light += RAINBOW * spectrum * (0.95 * rim + 0.30 * edge * edge);
    float near = 0.0;
    if (FOLLOWS > 0.0) {
        vec2 away = (px - u_pointer.xy) / (130.0 * u_ppp);
        near = exp(-dot(away, away)) * u_pointer.z * FOLLOWS;
        light += near * REFLECTION * (0.055 + 0.85 * rim + 0.16 * edge * edge);
    }
    if (GLEAMS > 0.0) {
        float along = dot(px, vec2(0.94, 0.34)) / u_ppp - mod(u_time * 240.0, 3600.0) + 300.0;
        float gleam = exp(-along * along / 9000.0);
        light += gleam * REFLECTION * (0.035 + 0.5 * rim);
    }

    vec3 tint = mix(TINT.rgb, TINT2.rgb, TINT2.a * clamp(0.5 + dot(p / max(half_size, vec2(1.0)), GRADIENT) * 0.5, 0.0, 1.0));
    vec3 inner_glow = glow_color * (glow * 0.32 * exp(-depth / (glow_size * 0.5)));

    if (FILM > 0.5) {
        // Laid over what is there: its colour, and the light added.
        vec3 c = tint * TINT.a + light * (0.35 + 0.65 * TINT.a) + inner_glow;
        o_color = vec4(c, TINT.a) * (cover * PRESENCE) + around;
        return;
    }

    float lod = clamp(log2(max(BLUR * u_ppp * u_scale * 0.8, 1.0)), 0.0, u_levels - 1.0);
    // The edge is a lens: it shows what lies further in.
    float bend = 1.0 - sqrt(max(1.0 - edge * edge, 0.0));
    vec2 shift = -n * bend * REFRACTION * u_ppp;
    vec3 c = behind(px + shift, lod);
    if (DISPERSION > 0.0 && bend > 0.02) {
        c.r = behind(px + shift * (1.0 + 0.5 * DISPERSION), lod).r;
        c.b = behind(px + shift * (1.0 - 0.5 * DISPERSION), lod).b;
    }
    float grey = dot(c, vec3(0.299, 0.587, 0.114));
    c = max(mix(vec3(grey), c, SATURATION), 0.0) * BRIGHTNESS;
    c = mix(c, tint, TINT.a);
    c *= 1.0 - 0.16 * edge * edge * back * REFLECTION;
    // (Light on light glass must not wash the text out.)
    c += (light + inner_glow) * (1.0 - 0.45 * min(c, 1.0));
    c += (hash(px) - 0.5) / 255.0;
    o_color = vec4(clamp(c, 0.0, 1.0), 1.0) * (cover * PRESENCE) + around;
}
