// What shows around the picture of somebody who talks.
uniform vec4 u_quad;
uniform vec2 u_size;
uniform float u_time;
// The picture's half size and how far this reaches past it (pixels), which
// effect, and how much of it there is.
uniform vec4 u_way;
uniform vec4 u_color;
out vec4 o_color;

const float PI = 3.14159265;

float rand(float n) {
    return fract(sin(n * 91.3458 + 4.137) * 47453.5453);
}

float rand2(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(rand2(i), rand2(i + vec2(1.0, 0.0)), f.x), mix(rand2(i + vec2(0.0, 1.0)), rand2(i + 1.0), f.x), f.y);
}

vec3 hue(float h) {
    return clamp(abs(fract(h + vec3(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0) - 1.0, 0.0, 1.0);
}

void main() {
    vec2 p = vec2(gl_FragCoord.x, u_size.y - gl_FragCoord.y) - (u_quad.xy + u_quad.zw) * 0.5;
    float r = length(p);
    // From the picture's edge (0) to as far as it goes (1).
    float d = (r - u_way.x) / u_way.y;
    float px = 1.0 / u_way.y;
    if (d < -2.0 * px || d > 1.0) {
        discard;
    }
    int effect = int(u_way.z + 0.5);
    vec3 c = u_color.rgb;
    vec3 light = mix(c, vec3(1.0), 0.55);
    float a = 0.0;
    // (Upwards is 0; the same all the way round.)
    vec2 way = p / max(r, 0.001);
    float angle = atan(way.x, -way.y);
    if (effect == 0) { // waves
        for (int i = 0; i < 3; i++) {
            float k = fract(u_time * 0.55 + float(i) / 3.0);
            float ring = abs(d - k) * u_way.y;
            a += pow(1.0 - k, 1.4) * (smoothstep(2.2, 0.6, ring) + 0.45 * exp(-ring * ring / (0.012 * u_way.y * u_way.y)));
        }
        c = mix(c, light, 0.35);
    } else if (effect == 1) { // bars
        const float N = 44.0;
        float at = (angle / (2.0 * PI) + 0.5) * N;
        float bar = floor(at);
        // (The same on both sides, like a voice's picture.)
        float twin = min(bar, N - 1.0 - bar);
        float high = noise(vec2(twin * 0.55, u_time * 3.2)) * 0.65 + noise(vec2(twin * 1.7, u_time * 7.0)) * 0.35;
        high = 0.10 + 0.86 * high * high * 1.35;
        float across = abs(fract(at) - 0.5) / N * 2.0 * PI * r;
        float half_width = 2.0 * PI * u_way.x / N * 0.29;
        float along = max(0.05 - d, d - high) * u_way.y;
        a = smoothstep(half_width + 0.6, half_width - 0.6, length(vec2(across, max(along + half_width, 0.0))));
        c = mix(c, light, d);
    } else if (effect == 2) { // fire
        float up = 0.5 - 0.5 * way.y;
        vec2 q = p / u_way.x;
        float n = noise(q * 3.2 + vec2(0.0, u_time * 2.6)) * 0.6 + noise(q * 7.0 + vec2(3.0, u_time * 4.4)) * 0.4;
        float reach = (0.30 + 0.70 * up) * (0.35 + 1.05 * n);
        float hot = clamp(1.0 - d / reach, 0.0, 1.0);
        a = smoothstep(0.0, 0.45, hot);
        c = mix(c * 0.9, light, hot * hot);
        c = mix(c, vec3(1.0), 0.6 * smoothstep(0.75, 1.0, hot));
    } else if (effect == 3) { // electric
        for (int i = 0; i < 3; i++) {
            float n = float(i);
            float beat = floor(u_time * (9.0 + 2.0 * n));
            float turn = angle + 2.1 * n + beat * 0.7;
            vec2 round_ = vec2(sin(turn), cos(turn));
            float jag = noise(round_ * 3.0 + beat * 5.3 + n * 9.0) * 0.7 + noise(round_ * 9.0 + beat * 3.1) * 0.35;
            float far = abs(d - 0.05 - 0.62 * jag * jag) * u_way.y;
            float lit = smoothstep(0.15, 0.55, noise(vec2(beat * 1.7 + n * 4.0, turn * 0.9)));
            a += (smoothstep(1.6, 0.4, far) + 0.38 * exp(-far * far / 22.0)) * (0.35 + 0.65 * lit);
        }
        c = mix(c, vec3(1.0), clamp(a * 0.55, 0.0, 0.8));
    } else if (effect == 4) { // rainbow
        float thick = 0.17 + 0.09 * sin(u_time * 5.0) + 0.10 * noise(vec2(sin(angle) * 2.0, cos(angle) * 2.0) + u_time * 1.6);
        float far = max(d - thick, 0.0);
        a = smoothstep(-1.5 * px, 0.5 * px, d) * exp(-far * far * 14.0);
        c = mix(hue(angle / (2.0 * PI) + u_time * 0.22), vec3(1.0), 0.18);
    } else if (effect == 5) { // sparks
        for (int i = 0; i < 26; i++) {
            float n = float(i);
            float k = fract(u_time * (0.55 + 0.5 * rand(n)) + rand(n + 50.0));
            float out_ = 2.0 * PI * (rand(n + 9.0) + 0.618 * floor(u_time * (0.55 + 0.5 * rand(n)) + rand(n + 50.0)));
            vec2 to = vec2(sin(out_), -cos(out_));
            vec2 q = p - to * (u_way.x + u_way.y * 0.95 * (1.0 - (1.0 - k) * (1.0 - k)));
            float ahead = dot(q, to), across = dot(q, vec2(-to.y, to.x));
            float size = max(u_way.y * 0.055, 1.1) * (1.0 - k);
            float streak = length(vec2(across, ahead > 0.0 ? ahead : ahead * 0.28));
            a += smoothstep(size + 0.8, size - 0.6, streak) + 0.35 * exp(-dot(q, q) / (size * size * 9.0));
        }
        c = mix(c, light, clamp(a, 0.0, 1.0));
    } else if (effect == 6) { // heartbeat
        float beat = fract(u_time * 0.95);
        float push = exp(-beat * 7.0) + 0.7 * exp(-abs(beat - 0.24) * 16.0);
        float at_ = 0.06 + 0.42 * push;
        a = smoothstep(at_ + 0.05, at_ - 0.03, d) * (0.35 + 0.65 * push) + 0.5 * exp(-abs(d - at_) * 14.0) * push;
        c = mix(c, light, push * 0.5);
    } else if (effect == 7) { // halo
        float ring = abs(length(p * vec2(1.0, 1.0 + 0.10 * sin(u_time * 1.1))) - u_way.x - u_way.y * 0.42);
        a = smoothstep(3.0, 1.2, ring) + 0.55 * exp(-ring * ring / (0.03 * u_way.y * u_way.y));
        a *= 0.72 + 0.28 * sin(u_time * 2.0 + angle * 2.0);
        c = mix(c, light, 0.6);
    } else if (effect == 8) { // spiral
        float arm = fract(angle / (2.0 * PI) * 5.0 - d * 1.5 - u_time * 0.55);
        a = smoothstep(0.42, 0.10, abs(arm - 0.5)) * (1.0 - d);
        c = mix(c, light, 1.0 - d);
    } else if (effect == 9) { // satellites
        for (int i = 0; i < 6; i++) {
            float n = float(i);
            float way_ = u_time * (1.7 - 0.22 * n) * (mod(n, 2.0) < 0.5 ? 1.0 : -1.0) + n * 2.4;
            float far = u_way.x + u_way.y * (0.12 + 0.14 * n);
            vec2 q = p - vec2(sin(way_), -cos(way_)) * far;
            float size = max(u_way.y * 0.085, 1.6);
            a += smoothstep(size, size - 1.4, length(q)) + 0.4 * exp(-dot(q, q) / (size * size * 5.0)) + 0.16 * smoothstep(1.3, 0.3, abs(r - far));
        }
        c = mix(c, light, clamp(a - 0.2, 0.0, 0.8));
    } else if (effect == 10) { // plasma
        vec2 q = p / u_way.x * 2.6;
        float v = sin(q.x * 2.0 + u_time * 2.1) + sin(q.y * 2.6 - u_time * 1.6) + sin((q.x + q.y) * 1.8 + u_time) + sin(length(q) * 4.0 - u_time * 3.0);
        a = (0.35 + 0.65 * smoothstep(-0.6, 1.6, v)) * pow(1.0 - d, 0.8);
        c = mix(mix(c, c.gbr, 0.55), light, 0.5 + 0.5 * sin(v * 1.7));
    } else if (effect == 11) { // smoke
        vec2 q = p / u_way.x;
        float n = noise(q * 2.4 + vec2(0.3 * sin(u_time * 0.7), u_time * 0.9)) * 0.55 + noise(q * 5.0 + vec2(u_time * 0.5, u_time * 1.4)) * 0.3 + noise(q * 11.0 + u_time) * 0.15;
        a = smoothstep(0.30, 0.78, n + 0.22 * (0.5 - 0.5 * way.y)) * (1.0 - d) * 1.1;
        c = mix(c, vec3(dot(light, vec3(0.333))), 0.45);
    } else if (effect == 12) { // ice
        const float N = 26.0;
        float at_ = (angle / (2.0 * PI) + 0.5) * N;
        float cell = floor(at_);
        float high = (0.30 + 0.62 * rand(cell)) * (0.70 + 0.30 * sin(u_time * 2.4 + cell * 1.9));
        float across = abs(fract(at_) - 0.5 - 0.25 * (rand(cell + 3.0) - 0.5)) * 2.0;
        float spike = high * (1.0 - across);
        a = smoothstep(0.0, 3.0 * px, spike - d) * 0.9;
        c = mix(mix(c, light, 0.55), vec3(1.0), smoothstep(0.10, 0.0, across) * 0.7 + 0.35 * d);
    } else if (effect == 13) { // vortex
        float turn = angle + 3.6 * d + u_time * 2.6;
        float n = noise(vec2(sin(turn), cos(turn)) * 2.2 + vec2(d * 3.0, u_time * 0.4));
        float lines = pow(0.5 + 0.5 * sin(turn * 7.0 + n * 5.0), 3.0);
        a = (lines * 0.9 + 0.18) * pow(1.0 - d, 1.3);
        c = mix(c, light, lines * 0.7);
    } else if (effect == 14) { // radar
        float behind = fract(-(angle / (2.0 * PI)) + u_time * 0.42);
        a = pow(1.0 - behind, 5.0) * 0.85 * smoothstep(1.0, 0.95, d);
        a += 0.35 * smoothstep(1.2, 0.3, min(abs(d - 0.5), abs(d - 0.92)) * u_way.y);
        for (int i = 0; i < 4; i++) {
            float n = float(i);
            float where = 2.0 * PI * rand(n + 2.0);
            vec2 q = p - vec2(sin(where), -cos(where)) * (u_way.x + u_way.y * (0.25 + 0.55 * rand(n + 7.0)));
            float seen = pow(1.0 - fract(-where / (2.0 * PI) + u_time * 0.42), 2.0);
            a += smoothstep(3.0, 1.2, length(q)) * seen;
        }
    } else if (effect == 15) { // a sound's line
        float s = 0.0;
        for (int i = 1; i < 6; i++) {
            float n = float(i);
            s += sin(angle * (3.0 * n + 1.0) + u_time * (2.0 + 1.7 * n) * (mod(n, 2.0) < 0.5 ? 1.0 : -1.0)) / (n + 1.0);
        }
        s *= 0.55 + 0.45 * sin(u_time * 5.0);
        float one = abs(d - 0.40 - 0.24 * s) * u_way.y, two = abs(d - 0.40 + 0.24 * s) * u_way.y;
        a = smoothstep(2.0, 0.7, one) + 0.6 * smoothstep(1.7, 0.6, two) + 0.30 * exp(-min(one, two) * 0.35);
        c = mix(c, light, smoothstep(2.0, 0.7, one) * 0.7);
    } else if (effect == 16) { // comet
        float behind = fract(angle / (2.0 * PI) * -1.0 + u_time * 0.8);
        float thick = 0.20 * pow(1.0 - behind, 1.2) + 0.01;
        a = smoothstep(thick, thick * 0.3, abs(d - 0.30)) * pow(1.0 - behind, 1.6);
        float where = u_time * 0.8 * 2.0 * PI;
        vec2 q = p - vec2(sin(where), -cos(where)) * (u_way.x + u_way.y * 0.30);
        a += smoothstep(u_way.y * 0.20, u_way.y * 0.11, length(q)) + 0.8 * exp(-dot(q, q) / (0.05 * u_way.y * u_way.y));
        c = mix(c, vec3(1.0), clamp(pow(1.0 - behind, 6.0) + 0.9 * exp(-dot(q, q) / (0.05 * u_way.y * u_way.y)), 0.0, 0.85));
    } else if (effect == 17) { // double helix
        float s = sin(angle * 8.0 + u_time * 3.0);
        float one = abs(d - 0.45 - 0.30 * s) * u_way.y, two = abs(d - 0.45 + 0.30 * s) * u_way.y;
        float rung = smoothstep(1.4, 0.5, abs(sin(angle * 20.0 + u_time * 1.2)) * r * 0.05 * 3.0) * step(abs(d - 0.45), 0.30 * abs(s));
        a = smoothstep(2.4, 1.1, one) + smoothstep(2.4, 1.1, two) + 0.45 * rung;
        c = one < two ? mix(c, light, 0.7) : mix(c, c.brg, 0.45);
    } else if (effect == 18) { // energy shield
        vec2 q = p / max(u_way.y * 0.34, 5.0);
        const vec2 s = vec2(1.0, 1.7320508);
        vec4 h = floor(vec4(q, q - vec2(0.5, 1.0)) / s.xyxy) + 0.5;
        vec4 l = vec4(q - h.xy * s, q - (h.zw + 0.5) * s);
        bool first = dot(l.xy, l.xy) < dot(l.zw, l.zw);
        vec2 m = abs(first ? l.xy : l.zw), id = first ? h.xy : h.zw + 9.0;
        float edge = 0.5 - max(dot(m, s * 0.5), m.x);
        float lit = pow(0.5 + 0.5 * sin(u_time * 3.0 + rand2(id) * 6.283 - d * 4.0), 3.0);
        a = (smoothstep(0.10, 0.02, edge) * 0.75 + 0.55 * lit) * (1.0 - 0.75 * d);
        c = mix(c, light, lit * 0.8);
    } else if (effect == 19) { // water
        float level = 0.34 + 0.10 * sin(angle * 5.0 + u_time * 2.6) + 0.07 * sin(angle * 9.0 - u_time * 3.7) + 0.06 * sin(angle * 2.0 + u_time);
        float below = level - d;
        a = smoothstep(0.0, 3.0 * px, below) * (0.55 + 0.35 * d);
        a += 0.9 * smoothstep(2.4, 0.8, abs(below) * u_way.y);
        for (int i = 0; i < 7; i++) {
            float n = float(i), k = fract(u_time * (0.45 + 0.3 * rand(n)) + rand(n + 5.0));
            float where = 2.0 * PI * rand(n + 11.0 + floor(u_time * (0.45 + 0.3 * rand(n)) + rand(n + 5.0)));
            vec2 q = p - vec2(sin(where), -cos(where)) * (u_way.x + u_way.y * (0.35 + 0.95 * k * (1.0 - k) * 2.0));
            a += smoothstep(3.2 * (1.0 - 0.5 * k), 1.0, length(q)) * step(0.05, k);
        }
        c = mix(c, light, smoothstep(0.25, 0.0, below));
    } else if (effect == 20) { // rays of the sun
        float wide = pow(0.5 + 0.5 * cos(angle * 12.0 + u_time * 0.8), 3.0), thin = pow(0.5 + 0.5 * cos(angle * 18.0 - u_time * 1.3 + 1.0), 6.0);
        float far = 0.35 + 0.60 * wide * (0.75 + 0.25 * sin(u_time * 3.0));
        a = max(wide * smoothstep(far, 0.0, d), 0.7 * thin * smoothstep(0.75, 0.0, d)) + 0.5 * exp(-d * 9.0);
        c = mix(light, c, d);
    } else if (effect == 21) { // pixels
        float cell = max(floor(u_way.y * 0.15), 3.0);
        vec2 q = floor(p / cell);
        float far = (length((q + 0.5) * cell) - u_way.x) / u_way.y;
        float beat = floor(u_time * 8.0);
        float n = rand2(q + vec2(beat * 0.37, floor(beat * 0.5) * 1.7));
        vec2 in_ = abs(fract(p / cell) - 0.5);
        a = step(far * 1.25, n) * step(0.0, far) * step(max(in_.x, in_.y), 0.42) * (1.0 - 0.6 * far);
        c = mix(c, light, step(0.75, rand2(q + 3.0)));
    } else if (effect == 22) { // ink
        vec2 q = vec2(sin(angle), cos(angle));
        float n = noise(q * 1.7 + u_time * 0.55) * 0.55 + noise(q * 4.2 - u_time * 0.8) * 0.45;
        float edge = 0.12 + 1.15 * n * n;
        a = smoothstep(0.0, 4.0 * px, edge - d) * 0.92;
        for (int i = 0; i < 6; i++) {
            float m = float(i), where = 2.0 * PI * rand(m + 21.0) + 0.2 * sin(u_time + m);
            vec2 o = p - vec2(sin(where), -cos(where)) * (u_way.x + u_way.y * (0.62 + 0.22 * sin(u_time * 0.9 + m * 2.0)));
            float size = u_way.y * (0.05 + 0.06 * rand(m + 4.0));
            a = max(a, smoothstep(size + 0.8, size - 0.8, length(o)));
        }
        c = mix(c * 0.55, c, smoothstep(edge - 0.25, edge, d));
    } else if (effect == 23) { // stars
        for (int i = 0; i < 18; i++) {
            float n = float(i), where = 2.0 * PI * (n / 18.0 + 0.04 * rand(n)) + u_time * 0.12;
            vec2 q = p - vec2(sin(where), -cos(where)) * (u_way.x + u_way.y * (0.18 + 0.66 * rand(n + 31.0)));
            float lit = pow(0.5 + 0.5 * sin(u_time * (2.0 + 2.5 * rand(n + 2.0)) + n * 1.9), 2.0);
            float size = u_way.y * (0.13 + 0.12 * rand(n + 8.0)) * (0.35 + 0.65 * lit);
            vec2 m = abs(q) / size;
            a += (smoothstep(1.0, 0.0, pow(m.x, 0.55) + pow(m.y, 0.55)) * 1.6 + 0.35 * exp(-dot(m, m) * 3.0)) * (0.3 + 0.7 * lit);
        }
        c = mix(c, vec3(1.0), clamp(a * 0.6, 0.0, 0.9));
    } else if (effect == 24) { // blossom
        float open = 0.62 + 0.30 * sin(u_time * 1.8);
        float outer = abs(cos(angle * 4.0 + u_time * 0.35)), inner = abs(sin(angle * 4.0 + u_time * 0.35));
        float one = open * (0.30 + 0.70 * sqrt(outer)), two = open * 0.68 * (0.30 + 0.70 * sqrt(inner));
        a = smoothstep(0.0, 4.0 * px, one - d) * 0.72;
        float line_ = smoothstep(2.0, 0.6, abs(one - d) * u_way.y);
        c = mix(c, light, 0.25 + 0.5 * d);
        float front = smoothstep(0.0, 4.0 * px, two - d);
        c = mix(c, light, front * 0.75);
        a = max(max(a, front * 0.9), line_);
    } else if (effect == 25) { // glitch
        float beat = floor(u_time * 11.0);
        float band = floor(p.y / max(u_way.y * 0.22, 3.0));
        float shift = (rand2(vec2(band, beat)) - 0.5) * u_way.y * 1.1 * step(0.45, rand2(vec2(band + 5.0, beat)));
        vec3 rings;
        for (int i = 0; i < 3; i++) {
            float x = p.x + shift + float(i - 1) * u_way.y * 0.10;
            rings[i] = smoothstep(u_way.y * 0.16, u_way.y * 0.10, abs(length(vec2(x, p.y)) - u_way.x - u_way.y * 0.22));
        }
        a = max(rings.r, max(rings.g, rings.b));
        c = mix(rings / max(a, 0.001), c, 0.35);
    } else if (effect == 26) { // lasers
        for (int i = 0; i < 8; i++) {
            float n = float(i), beat = floor(u_time * 3.0 + n * 0.37), on = fract(u_time * 3.0 + n * 0.37);
            float where = 2.0 * PI * rand(n * 7.0 + beat);
            vec2 to = vec2(sin(where), -cos(where));
            float across = abs(dot(p, vec2(-to.y, to.x))), ahead = dot(p, to);
            float lit = step(0.0, ahead) * (1.0 - on) * smoothstep(0.0, 0.08, on);
            a += (smoothstep(1.8, 0.5, across) + 0.5 * exp(-across * 0.38)) * lit;
        }
        c = mix(c, vec3(1.0), clamp(a - 0.45, 0.0, 0.8));
    } else if (effect == 27) { // bubbles
        for (int i = 0; i < 14; i++) {
            float n = float(i), k = fract(u_time * (0.30 + 0.25 * rand(n)) + rand(n + 13.0));
            float where = 2.0 * PI * rand(n + 17.0) + 0.35 * sin(u_time * 1.5 + n);
            vec2 q = p - vec2(sin(where), -cos(where)) * (u_way.x + u_way.y * 0.88 * k);
            float size = u_way.y * (0.07 + 0.10 * rand(n + 23.0)) * (0.4 + 0.6 * k), l = length(q);
            float show = 1.0 - smoothstep(0.8, 1.0, k);
            a += (smoothstep(1.6, 0.4, abs(l - size)) * 0.9 + 0.22 * step(l, size) + smoothstep(size * 0.32, size * 0.10, length(q + size * vec2(0.35)))) * show;
        }
        c = mix(c, light, 0.55);
    } else if (effect == 28) { // runes
        const float N = 18.0;
        float at_ = (angle + u_time * 0.35) / (2.0 * PI) * N;
        float cell = mod(floor(at_), N);
        vec2 q = vec2(fract(at_) - 0.5, (d - 0.48) * 1.55) * vec2(1.25, 1.0);
        float mark = 9.0;
        for (int i = 0; i < 4; i++) {
            float n = float(i);
            vec2 s = vec2(rand(cell * 3.1 + n) - 0.5, rand(cell * 5.7 + n) - 0.5) * vec2(0.62, 0.85), e = vec2(rand(cell * 2.3 + n + 9.0) - 0.5, rand(cell * 1.9 + n + 4.0) - 0.5) * vec2(0.62, 0.85);
            vec2 g = e - s;
            mark = min(mark, length(q - s - g * clamp(dot(q - s, g) / max(dot(g, g), 0.001), 0.0, 1.0)));
        }
        float lit = 0.55 + 0.45 * sin(u_time * 3.0 + cell * 1.7);
        a = smoothstep(0.085, 0.035, mark) * lit + 0.35 * exp(-mark * 14.0) * lit;
        a += 0.55 * smoothstep(1.6, 0.5, min(abs(d - 0.07), abs(d - 0.90)) * u_way.y);
        c = mix(c, light, 0.45 * lit);
    } else { // northern lights
        vec2 q = vec2(sin(angle), cos(angle));
        float curtain = noise(q * 2.6 + vec2(u_time * 0.35, 0.0)) * 0.6 + noise(q * 7.0 + vec2(0.0, u_time * 0.8)) * 0.4;
        float high = 0.25 + 0.85 * curtain;
        a = smoothstep(high, 0.0, d) * (0.45 + 0.55 * noise(vec2(angle * 14.0, u_time * 1.4)));
        c = mix(c, mix(c.gbr, light, 0.35), smoothstep(0.0, 0.8, d + 0.35 * sin(angle * 2.0 + u_time * 0.6)));
    }
    // Nothing is cut off at its end, nor over the picture.
    a = clamp(a, 0.0, 1.0) * smoothstep(1.0, 0.86, d) * smoothstep(-1.5 * px, 0.5 * px, d) * u_way.w;
    o_color = vec4(c * a, a * 0.92);
}
