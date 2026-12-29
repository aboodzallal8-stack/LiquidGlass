// What lies behind the glass.
uniform vec4 u_quad;
uniform vec2 u_size;
uniform float u_time;
uniform vec4 u_colors[4];
// Scene (as in `State::scene`), brightness, and the direction of a gradient.
uniform vec4 u_scene;
// Its round corners, in pixels.
uniform float u_radius;
out vec4 o_color;

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

vec3 aurora(vec2 uv, float aspect) {
    float t = u_time * 0.12;
    vec2 q = uv + 0.07 * sin(vec2(uv.y * 3.3 + t, uv.x * 2.9 - t * 0.8));
    vec3 c = u_colors[0].rgb;
    for (int i = 1; i < 4; i++) {
        float k = float(i);
        vec2 at = 0.5 + 0.42 * vec2(sin(t * (0.5 + 0.13 * k) + k * 2.2), cos(t * (0.41 + 0.09 * k) + k * 1.7));
        vec2 d = (q - at) * vec2(aspect, 1.0);
        c = mix(c, u_colors[i].rgb, 0.9 * exp(-dot(d, d) * 4.5));
    }
    // Ribbons of light, for the glass to bend.
    for (int i = 0; i < 3; i++) {
        float k = float(i);
        float y = 0.24 + 0.27 * k + 0.13 * sin(uv.x * (2.4 + k) + t * (1.1 + 0.3 * k) + k * 2.0);
        float d = uv.y - y;
        c += u_colors[i + 1].rgb * (0.22 * exp(-abs(d) * (d > 0.0 ? 9.0 : 70.0)));
    }
    return c;
}

// Between the four colours, round and round.
vec3 around(float k) {
    k = fract(k) * 4.0;
    int i = int(k);
    return mix(u_colors[i].rgb, u_colors[(i + 1) % 4].rgb, smoothstep(0.0, 1.0, fract(k)));
}

vec3 waves(vec2 uv, float aspect) {
    float t = u_time * 0.25;
    vec3 c = mix(u_colors[0].rgb, u_colors[1].rgb, 0.35 * (1.0 - uv.y));
    for (int i = 0; i < 6; i++) {
        float k = float(i);
        float top = 0.20 + 0.135 * k + 0.055 * sin(uv.x * aspect * (1.7 + 0.35 * k) + t * (1.0 - 0.12 * k) + k * 1.9) + 0.02 * sin(uv.x * aspect * 5.3 - t * 1.4 + k);
        float d = uv.y - top;
        vec3 water = mix(u_colors[1 + i % 3].rgb, u_colors[0].rgb, 0.25 + 0.55 * clamp(d * 3.0, 0.0, 1.0));
        c = mix(c, water, 0.8 * smoothstep(0.0, 0.004, d));
        c += u_colors[1 + i % 3].rgb * 0.35 * exp(-abs(d) * 120.0);
    }
    return c;
}

vec3 space(vec2 uv, float aspect) {
    vec2 p = uv * vec2(aspect, 1.0);
    vec3 c = mix(u_colors[0].rgb * 0.45, aurora(uv, aspect), 0.55);
    for (int i = 0; i < 3; i++) {
        float k = float(i);
        vec2 q = p * (14.0 + 12.0 * k) + vec2(u_time * (0.05 + 0.03 * k), k * 7.3);
        vec2 cell = floor(q);
        float h = hash(cell);
        vec2 off = fract(q) - 0.2 - 0.6 * vec2(hash(cell + 3.1), hash(cell + 7.7));
        float twinkle = 0.55 + 0.45 * sin(u_time * (1.0 + 2.0 * h) + h * 40.0);
        float near = exp(-dot(off, off) * (260.0 - 60.0 * k));
        c += step(0.62, h) * near * twinkle * mix(vec3(1.0), u_colors[3].rgb, 0.3) * (1.3 - 0.3 * k);
        // (A few glow wide enough to show through blurred glass.)
        c += step(0.9, h) * exp(-dot(off, off) * 16.0) * twinkle * 0.5 * mix(vec3(1.0), u_colors[3].rgb, 0.5);
    }
    return c;
}

vec3 lava(vec2 uv, float aspect) {
    vec2 p = (uv - 0.5) * vec2(aspect, 1.0);
    float t = u_time * 0.16;
    float sum = 0.0, tone = 0.0;
    for (int i = 0; i < 9; i++) {
        float k = float(i);
        vec2 at = vec2(0.46 * aspect * sin(k * 2.4 + 0.35 * sin(t * 0.7 + k)), 0.62 * sin(t * (0.55 + 0.07 * k) + k * 1.9));
        float size = 0.10 + 0.05 * hash(vec2(k, 2.0));
        vec2 d = p - at;
        float w = size * size / (dot(d, d) + 0.0008);
        sum += w;
        tone += w * hash(vec2(k, 9.0));
    }
    float blob = smoothstep(0.9, 1.12, sum);
    vec3 warm = mix(u_colors[1].rgb, u_colors[2].rgb, clamp(tone / max(sum, 0.001) * 1.5 - 0.25, 0.0, 1.0));
    vec3 c = mix(u_colors[0].rgb, u_colors[3].rgb, 0.35 * uv.y) + u_colors[1].rgb * 0.22 * clamp(sum, 0.0, 1.0);
    return mix(c, warm * (0.82 + 0.25 * smoothstep(1.1, 2.6, sum)), blob);
}

vec3 rays(vec2 uv, float aspect) {
    vec2 p = (uv - vec2(0.28, -0.25)) * vec2(aspect, 1.0);
    float a = atan(p.x, p.y);
    float t = u_time * 0.10;
    float beam = 0.5 + 0.5 * sin(a * 13.0 + t * 1.3) * sin(a * 7.0 - t);
    beam = 0.55 * beam * beam + 0.45 * pow(0.5 + 0.5 * sin(a * 29.0 + t * 2.0), 3.0) * beam;
    float fade = exp(-length(p) * 0.85);
    vec3 c = mix(u_colors[0].rgb, u_colors[1].rgb, 0.45 * exp(-length(p) * 0.7));
    return c + mix(u_colors[2].rgb, u_colors[3].rgb, 0.5 + 0.5 * sin(a * 5.0 + t)) * beam * fade * 1.25;
}

vec3 silk(vec2 uv, float aspect) {
    vec2 p = uv * vec2(aspect, 1.0) * 1.7;
    float t = u_time * 0.09;
    for (int i = 1; i < 5; i++) {
        float k = float(i);
        p += vec2(0.42 / k * sin(k * 1.6 * p.y + t * 1.7 + k), 0.36 / k * cos(k * 1.5 * p.x - t + k * 2.0));
    }
    float fold = sin(p.x * 1.6 + p.y * 1.2);
    float shine = pow(0.5 + 0.5 * sin(p.x * 3.2 - p.y * 2.4), 6.0);
    return around(0.12 * p.x + 0.16 * p.y + t * 0.3) * (0.62 + 0.38 * fold) + 0.22 * shine * u_colors[2].rgb;
}

void main() {
    vec2 px = vec2(gl_FragCoord.x, u_size.y - gl_FragCoord.y);
    vec2 size = u_quad.zw - u_quad.xy;
    vec2 uv = (px - u_quad.xy) / size;
    vec3 c = u_colors[0].rgb;
    if (u_scene.x < 0.5) {
        c = aurora(uv, size.x / size.y);
    } else if (u_scene.x < 1.5) {
        // CSS's: the corners get the end colours.
        vec2 dir = u_scene.zw;
        float k = 3.0 * clamp(0.5 + dot((uv - 0.5) * size, dir) / dot(size, abs(dir)), 0.0, 1.0);
        c = k < 1.0 ? mix(u_colors[0].rgb, u_colors[1].rgb, k) : k < 2.0 ? mix(u_colors[1].rgb, u_colors[2].rgb, k - 1.0) : mix(u_colors[2].rgb, u_colors[3].rgb, k - 2.0);
    } else if (u_scene.x > 6.5) {
        c = silk(uv, size.x / size.y);
    } else if (u_scene.x > 5.5) {
        c = rays(uv, size.x / size.y);
    } else if (u_scene.x > 4.5) {
        c = lava(uv, size.x / size.y);
    } else if (u_scene.x > 3.5) {
        c = space(uv, size.x / size.y);
    } else if (u_scene.x > 2.5) {
        c = waves(uv, size.x / size.y);
    }
    vec2 q = abs(px - (u_quad.xy + u_quad.zw) * 0.5) - size * 0.5 + u_radius;
    float cover = u_radius > 0.0 ? clamp(0.5 - length(max(q, 0.0)) + u_radius, 0.0, 1.0) : 1.0;
    o_color = vec4(clamp(c * u_scene.y + (hash(px) - 0.5) / 255.0, 0.0, 1.0), 1.0) * cover;
}
