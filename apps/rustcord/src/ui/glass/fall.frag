// What each piece looks like, in a square from -1 to 1 with y up.
uniform float u_time;
// Where they show: a box, and its round corners.
uniform vec4 u_clip;
uniform float u_radius;
uniform float u_alpha;
// One colour for all, where a is 1.
uniform vec4 u_color;
in vec2 v_p;
in vec2 v_px;
flat in int v_kind;
flat in vec4 v_rand;
flat in float v_near;
flat in vec3 v_head;
uniform vec2 u_show;
// Pictures of one's own, side by side, and how many.
uniform sampler2D u_own;
uniform vec4 u_owns;
out vec4 o_color;

const float PI = 3.14159265;

float line(vec2 p, vec2 a, vec2 b, float w) {
    vec2 pa = p - a, ba = b - a;
    return w - length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0));
}

vec3 hue(float h) {
    return clamp(abs(fract(h + vec3(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0) - 1.0, 0.0, 1.0);
}

float heart(vec2 p) {
    p = vec2(abs(p.x), p.y + 0.55) / 1.35;
    if (p.y + p.x > 1.0) {
        return (sqrt(2.0) / 4.0 - length(p - vec2(0.25, 0.75))) * 1.35;
    }
    vec2 a = p - vec2(0.0, 1.0), b = p - 0.5 * max(p.x + p.y, 0.0);
    return -sqrt(min(dot(a, a), dot(b, b))) * sign(p.x - p.y) * 1.35;
}

float star(vec2 p, float r, float inner) {
    float a = mod(atan(p.x, p.y) + PI / 5.0, 2.0 * PI / 5.0) - PI / 5.0;
    vec2 q = length(p) * vec2(sin(abs(a)), cos(a));
    vec2 tip = vec2(0.0, r), dip = r * inner * vec2(sin(PI / 5.0), cos(PI / 5.0));
    // (The side from the tip to the dip; its normal points out.)
    vec2 e = dip - tip, n = normalize(vec2(-e.y, e.x));
    return -dot(q - tip, n);
}

float ellipse(vec2 p, vec2 r) {
    return (1.0 - length(p / r)) * min(r.x, r.y);
}

// Inside the triangle a, b, c (counterclockwise).
float tri(vec2 p, vec2 a, vec2 b, vec2 c) {
    vec2 e = b - a, f = c - b, g = a - c;
    float x = dot(p - a, vec2(-e.y, e.x)) / length(e), y = dot(p - b, vec2(-f.y, f.x)) / length(f);
    return min(min(x, y), dot(p - c, vec2(-g.y, g.x)) / length(g));
}

// How far to the left of the line from a to b.
float side(vec2 p, vec2 a, vec2 b) {
    vec2 e = normalize(b - a);
    return dot(p - a, vec2(-e.y, e.x));
}

// The tail of light at `s`, whose piece is at (0, `low`) and `head` big: x is
// the colour it glows in, y its white-hot middle and its sparks.
vec2 tail_light(vec2 s, float low, float head, vec4 rnd) {
    float up = (s.y - low) / (0.98 - low);
    if (up <= 0.0 || up >= 1.0) {
        return vec2(0.0);
    }
    float left = 1.0 - up;
    // As wide as the piece where it leaves it, and to a point from there.
    float wide = head * 0.80 * pow(left, 1.25) + 0.004;
    float x = abs(s.x) / wide;
    float veil = exp(-x * x * 2.6) * pow(left, 1.7);
    float core = exp(-pow(abs(s.x) / (wide * 0.22 + 0.003), 2.0)) * pow(left, 2.6);
    // Sparks that stay behind, each a small cross of light.
    vec2 grid = vec2(s.x * 8.0 + 0.5, s.y * 7.0 - u_time * 1.6 - rnd.x * 20.0);
    vec2 cell = floor(grid);
    float pick = fract(sin(dot(cell, vec2(127.1, 311.7)) + rnd.y * 40.0) * 43758.5453);
    vec2 at = abs(fract(grid) - 0.5 - 0.36 * (vec2(pick, fract(pick * 7.13)) * 2.0 - 1.0));
    float spark = step(0.55, pick) * (exp(-dot(at, at) * 130.0) + 0.6 * exp(-(at.x + at.y) * 11.0 - at.x * at.y * 500.0));
    spark *= smoothstep(head * 1.15, head * 0.35, abs(s.x)) * left * (0.35 + 0.65 * abs(sin(u_time * 4.0 + pick * 40.0)));
    return vec2(veil, 0.75 * core + spark) * smoothstep(0.0, head * 0.9, up);
}

float bolt(vec2 p) {
    vec2 v[6] = vec2[6](vec2(0.22, 0.95), vec2(-0.48, -0.10), vec2(-0.04, -0.10), vec2(-0.22, -0.95), vec2(0.48, 0.18), vec2(0.04, 0.18));
    float d = 9.0, s = -1.0;
    for (int i = 0; i < 6; i++) {
        vec2 a = v[i], b = v[(i + 5) % 6];
        d = min(d, -line(p, a, b, 0.0));
        if ((a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x) {
            s = -s;
        }
    }
    return d * s;
}

// What is at `p` of a piece: how deep inside it (below 0: outside), its colour,
// the lines and marks on it, what glows without an edge, and how solid it is.
float piece(vec2 p, vec4 rnd, out vec3 c, out float dark, out float bright, out float glow, out float solid) {
    float r = length(p);
    float angle = atan(p.x, p.y);
    float f = 0.0;
    c = vec3(1.0);
    dark = 0.0;
    bright = 0.0;
    glow = 0.0;
    solid = 0.92;
    if (v_kind == 0) { // petal
        float y = (p.y + 0.9) / 1.75;
        f = y <= 0.0 || y >= 1.0 ? -0.05 - abs(p.x) - max(-y, y - 1.0) : 0.62 * pow(sin(PI * pow(y, 1.25)), 0.62) - abs(p.x);
        f = min(f, 0.85 - 0.34 * max(1.0 - abs(p.x) * 4.5, 0.0) - p.y);
        c = mix(vec3(0.96, 0.47, 0.66), vec3(1.0, 0.86, 0.92), clamp(y + 0.25 * rnd.w, 0.0, 1.0));
        dark = 0.10 * smoothstep(0.05, 0.0, abs(p.x)) * step(p.y, 0.35);
    } else if (v_kind == 1) { // blossom
        float k = abs(cos(2.5 * angle));
        f = 0.36 + 0.56 * pow(k, 0.55) - 0.16 * smoothstep(0.965, 1.0, k) - r;
        c = mix(vec3(0.93, 0.36, 0.58), vec3(1.0, 0.84, 0.91), smoothstep(0.05, 0.75, r));
        bright = 0.9 * smoothstep(0.06, 0.02, length(vec2((mod(angle, PI / 5.0) - PI / 10.0) * r, r - 0.3)));
        dark = 0.12 * smoothstep(0.12, 0.0, r);
    } else if (v_kind == 2) { // leaf
        float y = clamp((p.y + 0.75) / 1.65, 0.0, 1.0);
        f = max(0.56 * sin(PI * pow(y, 0.8)) * (1.0 - 0.25 * y) - abs(p.x) - (p.y < -0.75 || p.y > 0.9 ? 1.0 : 0.0), line(p, vec2(0.0, -0.98), vec2(0.0, -0.6), 0.045));
        c = mix(vec3(0.86, 0.36, 0.10), vec3(0.97, 0.72, 0.20), rnd.w);
        c = mix(c, vec3(0.45, 0.62, 0.20), step(0.72, rnd.y) * 0.8);
        float vein = abs(fract((p.y - abs(p.x) * 0.9) * 3.2) - 0.5) / 3.2;
        dark = 0.32 * max(smoothstep(0.05, 0.015, abs(p.x)), 0.6 * smoothstep(0.03, 0.0, vein));
    } else if (v_kind == 3) { // maple
        float reach = 0.0;
        for (int i = -2; i <= 2; i++) {
            float k = float(i);
            float off = abs(mod(angle - k * 0.92 + PI, 2.0 * PI) - PI);
            float len = 0.95 - 0.10 * k * k;
            float lobe = len * (1.0 - pow(clamp(off / 0.62, 0.0, 1.0), 0.75));
            reach = max(reach, lobe + 0.05 * abs(sin(off * 17.0)) * step(off, 0.4) * step(0.25, lobe));
        }
        f = max(max(reach, 0.24) - r, line(p, vec2(0.0, -0.95), vec2(0.0, 0.0), 0.045));
        c = mix(vec3(0.80, 0.16, 0.08), vec3(0.98, 0.56, 0.12), rnd.w);
        for (int i = -2; i <= 2; i++) {
            float k = float(i) * 0.92;
            dark = max(dark, 0.3 * smoothstep(0.035, 0.0, -line(p, vec2(0.0), 0.62 * vec2(sin(k), cos(k)), 0.0)));
        }
    } else if (v_kind == 4) { // snow
        float a = abs(mod(angle, PI / 3.0) - PI / 6.0);
        vec2 s = r * vec2(sin(a), cos(a));
        f = line(s, vec2(0.0), vec2(0.0, 0.88), 0.055);
        f = max(f, line(s, vec2(0.0, 0.52), vec2(0.20, 0.74), 0.045));
        f = max(f, line(s, vec2(0.0, 0.28), vec2(0.16, 0.45), 0.045));
        c = vec3(0.90, 0.96, 1.0);
        glow = 0.22 * exp(-r * r * 4.0);
    } else if (v_kind == 5) { // rain
        float y = (p.y + 1.0) * 0.5;
        f = 0.045 - abs(p.x);
        solid = 0.65 * (1.0 - y) * smoothstep(0.0, 0.06, y);
        c = vec3(0.68, 0.84, 1.0);
    } else if (v_kind == 6) { // heart
        f = heart(p);
        c = mix(vec3(0.96, 0.08, 0.26), vec3(1.0, 0.30, 0.56), rnd.w);
    } else if (v_kind == 7) { // star
        f = star(p, 0.92, 0.46);
        c = mix(vec3(1.0, 0.66, 0.10), vec3(1.0, 0.86, 0.32), rnd.w);
        glow = 0.18 * exp(-r * r * 3.0);
    } else if (v_kind == 8) { // sparkle
        float blink = 0.35 + 0.65 * abs(sin(u_time * (1.2 + rnd.y) + rnd.x * 6.283));
        vec2 a = abs(p) / (0.55 + 0.45 * blink);
        f = 0.96 - pow(pow(a.x, 0.5) + pow(a.y, 0.5), 2.0);
        c = mix(vec3(1.0, 0.95, 0.75), vec3(0.80, 0.88, 1.0), step(0.5, rnd.w));
        solid = blink;
        glow = 0.5 * blink * exp(-r * r * 7.0);
    } else if (v_kind == 9) { // bubble
        f = 0.88 - r;
        float rim = smoothstep(0.55, 0.88, r);
        c = mix(vec3(0.72, 0.90, 1.0), 0.6 + 0.4 * hue(angle / 6.283 + rnd.w), 0.45);
        solid = 0.10 + 0.62 * rim * rim;
        bright = 0.9 * smoothstep(0.20, 0.05, length((p - vec2(-0.36, 0.42)) * vec2(1.0, 1.5))) + 0.5 * smoothstep(0.10, 0.03, length(p - vec2(0.38, -0.42)));
    } else if (v_kind == 10) { // firefly
        float blink = 0.25 + 0.75 * pow(abs(sin(u_time * (0.6 + 0.5 * rnd.y) + rnd.x * 6.283)), 2.0);
        f = -1.0;
        c = mix(vec3(0.86, 1.0, 0.42), vec3(1.0, 0.86, 0.36), rnd.w);
        glow = blink * (0.9 * exp(-r * r * 60.0) + 0.42 * exp(-r * r * 7.0));
        bright = blink * exp(-r * r * 90.0);
    } else if (v_kind == 11) { // ember
        float blink = 0.6 + 0.4 * sin(u_time * (6.0 + 5.0 * rnd.y) + rnd.x * 6.283);
        f = -1.0;
        c = mix(vec3(1.0, 0.32, 0.06), vec3(1.0, 0.70, 0.22), rnd.w);
        glow = blink * (1.0 * exp(-r * r * 42.0) + 0.30 * exp(-r * r * 6.0));
    } else if (v_kind == 12) { // confetti
        vec2 b = abs(p) - (rnd.y > 0.5 ? vec2(0.32, 0.62) : vec2(0.46));
        f = rnd.y > 0.8 ? 0.48 - r : -max(b.x, b.y);
        c = mix(vec3(1.0), hue(rnd.w), 0.78);
    } else if (v_kind == 13) { // feather
        float x = p.x - 0.22 * (p.y * p.y - 0.4);
        float y = clamp((p.y + 0.6) / 1.5, 0.0, 1.0);
        f = max(0.30 * pow(sin(PI * pow(y, 0.7)), 0.7) - abs(x) - (p.y < -0.6 || p.y > 0.9 ? 1.0 : 0.0), min(0.03 - abs(x), p.y + 0.97));
        f -= 0.09 * smoothstep(0.86, 0.96, fract((p.y - abs(x) * 1.4) * 2.3 + rnd.x)) * smoothstep(0.05, 0.14, abs(x));
        c = mix(vec3(0.96, 0.97, 1.0), vec3(0.72, 0.80, 0.98), rnd.w * 0.7);
        dark = 0.22 * smoothstep(0.035, 0.0, abs(x)) + 0.10 * abs(sin((p.y - abs(x) * 1.4) * 34.0));
    } else if (v_kind == 14) { // clover
        vec2 s = p - vec2(0.0, 0.12);
        float turns = rnd.y > 0.75 ? 4.0 : 3.0;
        float a = mod(atan(s.x, s.y) + PI / turns, 2.0 * PI / turns) - PI / turns;
        vec2 l = length(s) * vec2(sin(a), cos(a));
        f = max(heart((l - vec2(0.0, 0.40)) * 2.35) / 2.35, line(p, vec2(0.14, -0.92), vec2(0.0, 0.1), 0.05));
        c = mix(vec3(0.18, 0.58, 0.26), vec3(0.46, 0.80, 0.34), rnd.w);
        bright = 0.18 * smoothstep(0.04, 0.0, abs(l.x)) * step(length(s), 0.6);
    } else if (v_kind == 15) { // butterfly
        vec2 s = vec2(abs(p.x), p.y + 0.04);
        float l = length(s), a = atan(s.y, s.x);
        float upper = 1.02 * pow(max(cos(clamp((a - 0.70) * 1.45, -1.57, 1.57)), 0.0), 0.55);
        float lower = 0.76 * pow(max(cos(clamp((a + 0.86) * 1.75, -1.57, 1.57)), 0.0), 0.50) * (1.0 + 0.08 * cos(a * 14.0));
        float wing = max(upper, lower) - l;
        float body = line(s, vec2(0.0, -0.42), vec2(0.0, 0.30), 0.060);
        f = max(wing * 0.55, max(body, line(s, vec2(0.02, 0.30), vec2(0.24, 0.78), 0.022)));
        vec3 own = hue(0.50 + 0.44 * rnd.w);
        c = mix(mix(vec3(1.0), own, 0.55), own * vec3(0.75, 0.62, 0.95), smoothstep(0.10, 0.85, l));
        float veins = smoothstep(0.035, 0.0, abs(fract(a * 1.9 + 0.2) - 0.5) / 1.9 * l) * smoothstep(0.12, 0.3, l);
        dark = max(max(0.86 * smoothstep(0.19, 0.09, wing), 0.34 * veins), 0.9 * step(0.0, max(body, -wing)));
        // Pale dots in the dark edge.
        bright = 0.9 * smoothstep(0.034, 0.016, length(vec2((abs(fract(a * 3.2) - 0.5)) / 3.2 * l, wing - 0.085))) * step(0.3, l);
        dark *= 1.0 - bright;
    } else if (v_kind == 16) { // moon
        f = min(0.86 - r, length(p - vec2(0.38, 0.16)) - 0.68);
        c = vec3(1.0, 0.82, 0.38);
        glow = 0.16 * exp(-r * r * 2.4);
    } else if (v_kind == 17) { // diamond
        vec2 s = vec2(abs(p.x), p.y);
        f = min(0.52 - p.y, (0.9 - 1.0 * s.x + (p.y > 0.12 ? -(p.y - 0.12) * 0.9 : (p.y - 0.12) * 0.92)) * 0.72);
        c = mix(vec3(0.46, 0.82, 1.0), vec3(0.88, 0.97, 1.0), 0.5 + 0.5 * sin(floor((p.x + 1.0) * 3.0 + p.y) * 2.4 + rnd.w * 6.0));
        dark = 0.3 * smoothstep(0.03, 0.0, abs(p.y - 0.12)) + 0.22 * smoothstep(0.03, 0.0, abs(s.x - (p.y + 0.88) * 0.34) * step(p.y, 0.12) + step(0.12, p.y));
        bright = 0.5 * pow(abs(sin(u_time * 1.4 + rnd.x * 6.283)), 12.0);
    } else if (v_kind == 18) { // note
        vec2 b = mat2(0.94, 0.34, -0.34, 0.94) * (p - vec2(-0.26, -0.58));
        f = 0.24 * (1.0 - length(b / vec2(0.32, 0.23)));
        f = max(f, line(p, vec2(0.02, -0.54), vec2(0.02, 0.80), 0.055));
        f = max(f, line(p, vec2(0.02, 0.76), vec2(0.42, 0.34), 0.09 - 0.05 * p.x));
        c = 0.45 + 0.55 * hue(rnd.w);
    } else if (v_kind == 19) { // ghost
        float side = 0.58 - abs(p.x);
        float hem = p.y + 0.74 + 0.10 * cos(p.x * 16.0);
        f = p.y > 0.22 ? 0.58 - length(p - vec2(0.0, 0.22)) : min(side, hem);
        c = vec3(0.93, 0.95, 1.0);
        solid = 0.78;
        vec2 s = vec2(abs(p.x), p.y);
        dark = 0.85 * max(smoothstep(0.02, -0.02, length((s - vec2(0.21, 0.26)) * vec2(1.25, 0.85)) - 0.10), smoothstep(0.02, -0.02, length(p - vec2(0.0, 0.02)) - 0.07));
    } else if (v_kind == 20) { // balloon
        vec2 s = p - vec2(0.0, 0.32);
        s.x *= 1.0 + 0.22 * max(-s.y, 0.0);
        f = max(ellipse(s, vec2(0.52, 0.60)), min(0.09 - abs(p.x) + (-0.26 - p.y) * 0.5, min(p.y + 0.38, -0.24 - p.y)));
        float thread = line(p, vec2(0.05 * sin(p.y * 9.0 + u_time * 1.5), clamp(p.y, -0.95, -0.36)), vec2(0.05 * sin(p.y * 9.0 + u_time * 1.5), clamp(p.y, -0.95, -0.36) + 0.001), 0.022);
        c = thread > f ? vec3(0.9) : mix(vec3(1.0), hue(rnd.w), 0.72);
        f = max(f, thread);
        dark = 0.28 * smoothstep(0.1, 0.6, length(s - vec2(-0.14, 0.16)));
        bright = 0.8 * smoothstep(0.16, 0.05, length((s - vec2(-0.20, 0.26)) * vec2(1.4, 0.9)));
    } else if (v_kind == 21) { // lantern
        vec2 s = p - vec2(0.0, 0.10);
        float body = ellipse(s, vec2(0.66, 0.52));
        float caps = min(0.26 - abs(p.x), 0.07 - abs(abs(s.y) - 0.52));
        float tail = max(line(p, vec2(0.0, -0.5), vec2(0.0, -0.95), 0.05), line(p, vec2(0.0, 0.6), vec2(0.0, 0.92), 0.03));
        f = max(body, max(caps, tail));
        float light = exp(-dot(s, s) * 3.0) * (0.85 + 0.15 * sin(u_time * 3.0 + rnd.x * 6.283));
        c = body > max(caps, tail) ? mix(vec3(0.86, 0.12, 0.08), vec3(1.0, 0.80, 0.36), light) : vec3(0.95, 0.72, 0.25);
        dark = body > caps ? 0.22 * smoothstep(0.03, 0.0, abs(abs(s.x) - 0.36 * sqrt(max(1.0 - s.y * s.y / 0.27, 0.0)))) : 0.0;
        glow = 0.42 * exp(-dot(s, s) * 2.6);
    } else if (v_kind == 22) { // fish
        float body = ellipse(p - vec2(0.14, 0.0), vec2(0.62, 0.36));
        float wag = 0.10 * sin(u_time * 6.0 + rnd.x * 6.283);
        float tail = min(min(-0.30 - p.x, p.x + 0.88 - 0.6 * abs(p.y - wag) * 0.5), (-p.x - 0.26) * 0.85 - abs(p.y - wag));
        float fin = min(min(p.y - 0.2, 0.52 - p.y), min(p.x + 0.22 - (p.y - 0.2) * 0.2, 0.28 - p.x - (p.y - 0.2) * 0.8));
        f = max(body, max(tail, fin));
        c = mix(hue(0.02 + 0.12 * rnd.w), hue(0.5 + 0.15 * rnd.w), step(0.55, rnd.y));
        c = mix(vec3(1.0), c, 0.8);
        bright = 0.75 * smoothstep(0.03, 0.0, abs(abs(p.x - 0.08) - 0.16) - 0.045) * step(0.0, body) * step(rnd.y, 0.8);
        dark = 0.9 * smoothstep(0.02, -0.02, length(p - vec2(0.52, 0.08)) - 0.065);
        bright *= 1.0 - dark;
    } else if (v_kind == 23) { // planet
        vec2 s = mat2(0.94, -0.34, 0.34, 0.94) * p;
        float ball = 0.52 - r;
        float ring = 0.075 - abs(length(s / vec2(1.0, 0.30)) - 0.86) * 0.62;
        bool front = s.y < 0.0 || ball < 0.0;
        f = max(ball, ring);
        vec3 own = mix(vec3(1.0), hue(rnd.w), 0.6);
        c = ring > 0.0 && front ? mix(vec3(1.0, 0.92, 0.75), own, 0.25) : own;
        dark = ring > 0.0 && front ? 0.0 : 0.22 * smoothstep(-0.2, 0.4, sin(s.y * 15.0 + rnd.x * 6.0)) + 0.45 * smoothstep(0.2, 0.75, length(p - vec2(-0.2, 0.22)));
    } else if (v_kind == 24) { // paw
        vec2 s = vec2(abs(p.x), p.y);
        f = max(ellipse(p - vec2(0.0, -0.32), vec2(0.46, 0.36)), ellipse(s - vec2(0.24, 0.46), vec2(0.17, 0.25)));
        f = max(f, ellipse(mat2(0.90, 0.43, -0.43, 0.90) * (s - vec2(0.62, 0.12)), vec2(0.15, 0.23)));
        c = mix(vec3(0.98, 0.72, 0.62), vec3(0.72, 0.52, 0.42), rnd.w);
    } else if (v_kind == 25) { // crown
        float zig = abs(fract((p.x + 0.8) / 0.8) - 0.5) * 2.0;
        float top = -0.12 + (0.62 + 0.12 * (1.0 - abs(p.x))) * (abs(p.x) > 0.4 ? zig : 1.0 - abs(p.x) / 0.4);
        f = min(min(0.80 - abs(p.x), p.y + 0.62), (top - p.y) * 0.5);
        vec2 s = vec2(abs(p.x), p.y);
        f = max(f, 0.09 - min(length(p - vec2(0.0, 0.68)), length(s - vec2(0.80, 0.56))));
        c = mix(vec3(1.0, 0.76, 0.20), vec3(1.0, 0.90, 0.50), 0.5 + 0.5 * p.y);
        float gem = min(length(p - vec2(0.0, -0.32)), length(s - vec2(0.46, -0.32)));
        c = mix(c, 0.2 + 0.8 * hue(rnd.w), smoothstep(0.13, 0.09, gem));
        dark = 0.25 * smoothstep(0.03, 0.0, abs(p.y + 0.50) - 0.005);
    } else if (v_kind == 26) { // lightning
        float flash = pow(abs(sin(u_time * (0.9 + rnd.y) + rnd.x * 6.283)), 24.0);
        f = bolt(p);
        c = mix(vec3(1.0, 0.84, 0.24), vec3(0.72, 0.86, 1.0), step(0.5, rnd.w));
        bright = 0.8 * flash;
        glow = (0.16 + 0.6 * flash) * exp(-r * r * 2.6);
    } else if (v_kind == 28) { // cat
        vec2 s = vec2(abs(p.x), p.y);
        f = max(ellipse(p - vec2(0.0, -0.12), vec2(0.74, 0.62)), tri(s, vec2(0.10, 0.36), vec2(0.72, 0.0), vec2(0.62, 0.92)));
        c = rnd.w < 0.34 ? vec3(0.97, 0.66, 0.30) : rnd.w < 0.67 ? vec3(0.62, 0.65, 0.72) : vec3(0.97, 0.94, 0.90);
        c = mix(c, vec3(1.0, 0.62, 0.68), smoothstep(-0.02, 0.02, max(tri(s, vec2(0.34, 0.36), vec2(0.60, 0.24), vec2(0.57, 0.70)), 0.075 - length((p - vec2(0.0, -0.22)) * vec2(0.8, 1.2)))));
        float eye = 0.13 - length((s - vec2(0.30, 0.02)) * vec2(1.15, 0.85));
        float mouth = min(length(s - vec2(0.09, -0.32)) - 0.075, -0.32 - p.y);
        float hairs = min(-line(s, vec2(0.46, -0.20), vec2(0.86, -0.14), 0.0), -line(s, vec2(0.46, -0.28), vec2(0.84, -0.34), 0.0));
        dark = max(0.92 * smoothstep(-0.02, 0.02, eye), 0.6 * max(smoothstep(0.035, 0.01, abs(length(s - vec2(0.09, -0.32)) - 0.09) + step(-0.31, p.y)), smoothstep(0.03, 0.005, hairs)));
        bright = 0.9 * smoothstep(0.055, 0.025, length(s - vec2(0.27, 0.07)));
        dark *= 1.0 - bright;
    } else if (v_kind == 29) { // strawberry
        vec2 s = p - vec2(0.0, -0.10);
        s.x *= 1.0 + 0.75 * max(-s.y, 0.0);
        float body = ellipse(s, vec2(0.68, 0.74));
        float leaves = max(star(p - vec2(0.0, 0.54), 0.46, 0.42), line(p, vec2(0.0, 0.54), vec2(0.08, 0.92), 0.05));
        f = max(body, leaves);
        vec2 cell = vec2(p.x * 3.4 + 0.5 * mod(floor(p.y * 3.4), 2.0), p.y * 3.4);
        c = leaves > 0.0 ? vec3(0.30, 0.70, 0.28) : mix(vec3(0.86, 0.08, 0.16), vec3(1.0, 0.30, 0.32), 0.5 + 0.5 * p.y);
        c = mix(c, vec3(1.0, 0.86, 0.45), leaves > 0.0 ? 0.0 : smoothstep(0.17, 0.10, length((fract(cell) - 0.5) * vec2(1.4, 0.9))) * step(0.06, body));
    } else if (v_kind == 30) { // candy
        float x = abs(p.x);
        float ball = 0.48 - r;
        float ends = min(min((x - 0.34) * 0.78 - abs(p.y) * 0.8, 0.96 - x - 0.05 * abs(sin(p.y * 16.0))), x - 0.40);
        f = max(ball, ends);
        vec3 own = mix(vec3(1.0), hue(rnd.w), 0.78);
        c = ball > 0.0 ? mix(own, vec3(1.0), smoothstep(-0.15, 0.15, sin(angle * 3.0 + r * 9.0))) : mix(own, vec3(1.0), 0.25);
        dark = ball > 0.0 ? 0.18 * smoothstep(0.25, 0.5, r) : 0.14 * abs(sin(p.y / max(x, 0.1) * 9.0));
    } else if (v_kind == 31) { // gift
        float x = abs(p.x);
        float box = min(0.62 - x, min(p.y + 0.86, 0.22 - p.y)), lid = min(0.72 - x, min(p.y - 0.16, 0.42 - p.y));
        vec2 b = mat2(0.86, 0.5, -0.5, 0.86) * (vec2(x, p.y) - vec2(0.26, 0.62));
        float bow = 0.055 - abs(ellipse(b, vec2(0.26, 0.16)) - 0.055);
        f = max(max(box, lid), bow);
        float ribbon = max(0.10 - x, bow);
        vec3 own = mix(vec3(1.0), hue(rnd.w), 0.80);
        c = mix(own, mix(vec3(1.0, 0.88, 0.42), vec3(1.0), step(0.5, rnd.y)), smoothstep(-0.02, 0.02, ribbon));
        dark = 0.28 * smoothstep(0.08, 0.0, 0.16 - p.y) * step(p.y, 0.16) * step(-0.5, box);
    } else if (v_kind == 32) { // skull
        vec2 s = vec2(abs(p.x), p.y);
        f = max(ellipse(p - vec2(0.0, 0.20), vec2(0.70, 0.64)), min(0.38 - s.x, min(p.y + 0.80, 0.1 - p.y)));
        c = vec3(0.95, 0.94, 0.90);
        float holes = max(0.19 - length((s - vec2(0.28, 0.12)) * vec2(1.0, 0.95)), tri(p, vec2(-0.09, -0.28), vec2(0.09, -0.28), vec2(0.0, -0.08)));
        dark = max(0.88 * smoothstep(-0.02, 0.02, holes), 0.6 * smoothstep(0.03, 0.01, abs(s.x - 0.13)) * step(p.y, -0.52));
    } else if (v_kind == 33) { // rocket
        vec2 s = vec2(abs(p.x), p.y);
        float body = min(ellipse(p - vec2(0.0, 0.05), vec2(0.36, 0.88)), p.y + 0.50);
        float fins = tri(s, vec2(0.20, -0.62), vec2(0.66, -0.70), vec2(0.24, 0.02));
        float flame = tri(p, vec2(0.0, -0.98 + 0.10 * sin(u_time * 23.0 + rnd.x * 6.0)), vec2(0.20, -0.50), vec2(-0.20, -0.50));
        f = max(body, max(fins, flame));
        vec3 own = mix(vec3(1.0), hue(rnd.w), 0.78);
        c = body > 0.0 ? mix(vec3(0.95, 0.96, 1.0), own, step(0.52, p.y)) : fins > flame ? own : mix(vec3(1.0, 0.45, 0.10), vec3(1.0, 0.90, 0.40), smoothstep(-0.9, -0.5, p.y));
        float glass = length(p - vec2(0.0, 0.22));
        c = mix(c, mix(vec3(0.22, 0.55, 0.95), own * 0.7, smoothstep(0.12, 0.14, glass)), smoothstep(0.20, 0.18, glass));
        glow = 0.45 * exp(-dot(p + vec2(0.0, 0.75), p + vec2(0.0, 0.75)) * 9.0);
    } else if (v_kind == 34) { // dandelion
        vec2 s = p - vec2(0.0, 0.22);
        float l = length(s), a = abs(mod(atan(s.x, s.y), PI / 8.0) - PI / 16.0);
        vec2 q = l * vec2(sin(a), cos(a));
        float puff = max(line(q, vec2(0.0), vec2(0.0, 0.62), 0.018), 0.075 - length(q - vec2(0.0, 0.64)));
        f = max(max(puff, 0.10 - l), line(p, vec2(0.0, 0.2), vec2(0.10 * sin(u_time + rnd.x * 6.0), -0.96), 0.03));
        c = l < 0.12 ? vec3(0.70, 0.60, 0.42) : p.y < -0.45 ? vec3(0.55, 0.78, 0.45) : vec3(0.97, 0.98, 1.0);
        solid = 0.86;
        glow = 0.20 * exp(-l * l * 4.0);
    } else if (v_kind == 35) { // sunflower
        f = 0.62 + 0.32 * pow(abs(cos(6.0 * angle)), 0.6) - r;
        c = mix(vec3(1.0, 0.62, 0.08), vec3(1.0, 0.88, 0.25), smoothstep(0.35, 0.9, r));
        c = mix(c, vec3(0.40, 0.23, 0.10), smoothstep(0.40, 0.36, r));
        dark = r < 0.38 ? 0.35 * smoothstep(0.2, 0.0, abs(sin(p.x * 24.0) * sin(p.y * 24.0)) - 0.25) : 0.16 * smoothstep(0.25, 0.0, abs(cos(6.0 * angle)));
    } else if (v_kind == 37) { // gem
        vec2 m = vec2(abs(p.x), p.y);
        f = min(min(0.62 - p.y, side(m, vec2(0.92, 0.18), vec2(0.55, 0.62))), side(m, vec2(0.0, -0.86), vec2(0.92, 0.18)));
        c = rnd.w < 0.34 ? vec3(0.35, 0.80, 1.0) : rnd.w < 0.67 ? vec3(0.95, 0.35, 0.60) : vec3(0.45, 0.90, 0.60);
        float cut = p.y > 0.18 ? 0.30 : 0.30 * clamp((p.y + 0.86) / 1.04, 0.0, 1.0);
        float facet = m.x < cut ? 0.0 : p.x < 0.0 ? 0.12 : 0.30;
        dark = facet + (p.y > 0.18 ? -0.14 : 0.04);
        bright = 0.45 * smoothstep(0.035, 0.0, min(abs(p.y - 0.18), abs(m.x - cut))) + 0.7 * smoothstep(0.03, 0.0, abs(abs(p.x + 0.42) + abs(p.y - 0.40) - 0.08));
        glow = 0.14 * exp(-r * r * 2.0);
    } else if (v_kind == 38) { // cherry
        vec2 a = p - vec2(-0.40, -0.45), b = p - vec2(0.42, -0.36);
        float fruit = 0.40 - min(length(a), length(b));
        float stem = max(line(p, vec2(-0.36, -0.12), vec2(0.10, 0.72), 0.035), line(p, vec2(0.40, 0.0), vec2(0.10, 0.72), 0.035));
        vec2 q = mat2(0.88, 0.47, -0.47, 0.88) * (p - vec2(0.42, 0.72));
        float leaf = ellipse(q, vec2(0.38, 0.17));
        f = max(max(fruit, stem), leaf);
        c = fruit > 0.0 ? vec3(0.86, 0.08, 0.20) : leaf > stem ? vec3(0.36, 0.72, 0.30) : vec3(0.45, 0.55, 0.22);
        vec2 near = length(a) < length(b) ? a : b;
        dark = fruit > 0.0 ? 0.35 * smoothstep(0.15, 0.42, length(near + vec2(-0.05, -0.08))) : 0.0;
        bright = 0.8 * smoothstep(0.10, 0.03, length(near - vec2(-0.13, 0.15)));
    } else if (v_kind == 39) { // sun
        float ray = abs(mod(angle, PI / 5.0) - PI / 10.0) / (PI / 10.0);
        f = max(0.48 - r, min(0.94 - 0.42 * (1.0 - ray) * 1.6 - r, r - 0.55));
        c = mix(vec3(1.0, 0.92, 0.45), vec3(1.0, 0.66, 0.12), smoothstep(0.0, 0.8, r));
        glow = 0.5 * exp(-r * r * 2.4);
    } else if (v_kind == 40) { // cloud
        f = max(max(0.40 - length(p - vec2(-0.10, 0.12)), 0.30 - length(p - vec2(0.36, 0.0))), 0.27 - length(p - vec2(-0.52, -0.08)));
        f = max(f, min(0.17 - abs(p.y + 0.18), 0.68 - abs(p.x)));
        f = max(f, 0.17 - length(vec2(abs(p.x + 0.0) - 0.68, p.y + 0.18)));
        c = mix(vec3(0.74, 0.84, 0.96), vec3(1.0), smoothstep(-0.35, 0.35, p.y));
        solid = 0.88;
    } else if (v_kind == 41) { // sword
        float wide = p.y > 0.66 ? 0.13 * (0.95 - p.y) / 0.29 : 0.13;
        float blade = min(min(wide - abs(p.x), p.y + 0.36), 0.95 - p.y);
        float guard = min(0.075 - abs(p.y + 0.40), 0.42 - abs(p.x));
        float grip = min(0.065 - abs(p.x), 0.20 - abs(p.y + 0.62));
        float knob = 0.115 - length(p - vec2(0.0, -0.86));
        f = max(max(blade, guard), max(grip, knob));
        c = guard > 0.0 || knob > 0.0 ? vec3(0.96, 0.76, 0.28) : p.y > -0.36 ? vec3(0.80, 0.87, 0.97) : vec3(0.48, 0.20, 0.16);
        dark = blade > 0.0 && p.x > 0.0 ? 0.26 : 0.0;
        bright = 0.55 * smoothstep(0.03, 0.0, abs(p.x)) * step(0.0, blade) + 0.8 * step(0.0, blade) * smoothstep(0.10, 0.0, abs(p.y + p.x - 0.3 - 0.5 * sin(u_time * 1.4 + rnd.x * 6.0)));
        solid = 0.97;
    } else if (v_kind == 42) { // flame
        float up = (p.y + 0.85) / 1.75;
        float sway = 0.13 * sin(u_time * 5.0 + rnd.x * 6.0 + up * 4.0) * up;
        float wide = 0.98 * pow(clamp(up, 0.0, 1.0), 0.52) * (1.0 - clamp(up, 0.0, 1.0));
        f = up <= 0.0 || up >= 1.0 ? -0.05 - abs(p.x - sway) - max(-up, up - 1.0) : wide * 1.45 - abs(p.x - sway);
        float core = smoothstep(0.0, 0.42, f) * (1.0 - 0.7 * up);
        c = mix(vec3(0.98, 0.30, 0.06), vec3(1.0, 0.82, 0.25), core * 1.5);
        bright = 0.7 * smoothstep(0.30, 0.55, f) * (1.0 - up);
        glow = 0.55 * exp(-dot(p + vec2(0.0, 0.2), p + vec2(0.0, 0.2)) * 2.6);
    } else if (v_kind == 43) { // bat
        float x = abs(p.x);
        float top = 0.34 - 0.55 * (x - 0.45) * (x - 0.45) - 0.35 * smoothstep(0.75, 1.0, x);
        float low = -0.10 + 0.20 * abs(sin(x * 9.5)) - 0.12 * x;
        f = min(min(top - p.y, p.y - low), 0.96 - x);
        f = max(f, max(ellipse(p - vec2(0.0, 0.02), vec2(0.17, 0.32)), 0.17 - length(p - vec2(0.0, 0.32))));
        f = max(f, tri(vec2(x, p.y), vec2(0.03, 0.42), vec2(0.17, 0.36), vec2(0.13, 0.64)));
        c = vec3(0.36, 0.24, 0.52);
        dark = 0.25 * smoothstep(0.05, 0.0, abs(fract(x * 3.0) - 0.5) / 3.0) * step(0.2, x);
        bright = 0.9 * smoothstep(0.045, 0.02, length(vec2(x - 0.065, p.y - 0.34)));
        solid = 0.95;
    } else if (v_kind == 44) { // rose
        vec2 q = p - vec2(0.0, 0.28);
        float l = length(q), a = atan(q.y, q.x);
        float bloom = 0.52 + 0.05 * sin(a * 5.0) - l;
        float stem = line(p, vec2(0.0, -0.2), vec2(0.06, -0.96), 0.04);
        vec2 k = mat2(0.80, 0.60, -0.60, 0.80) * (p - vec2(0.26, -0.52));
        float leaf = ellipse(k, vec2(0.27, 0.12));
        f = max(bloom, max(stem, leaf));
        c = bloom > 0.0 ? mix(vec3(0.72, 0.04, 0.16), vec3(0.98, 0.28, 0.40), smoothstep(0.05, 0.5, l)) : vec3(0.28, 0.62, 0.28);
        float turns = abs(fract(l * 4.6 - a / (2.0 * PI)) - 0.5);
        dark = bloom > 0.0 ? 0.42 * smoothstep(0.16, 0.0, turns) : 0.0;
    } else if (v_kind == 45) { // nova
        float a = angle + u_time * 0.15;
        float ray = pow(abs(cos(a * 2.0)), 22.0) + 0.45 * pow(abs(sin(a * 2.0)), 34.0) + 0.16 * pow(abs(cos(a * 8.0)), 6.0);
        f = 0.15 + 0.80 * ray * 0.9 - r;
        c = mix(vec3(1.0, 0.97, 0.86), rnd.w < 0.5 ? vec3(1.0, 0.72, 0.32) : vec3(0.52, 0.74, 1.0), smoothstep(0.05, 0.75, r));
        bright = 0.9 * exp(-r * r * 22.0);
        glow = 0.75 * exp(-r * r * 9.0) + 0.18 * exp(-pow((r - 0.62) / 0.05, 2.0));
        solid = 0.75;
    } else if (v_kind == 46) { // galaxy
        vec2 s = mat2(0.94, -0.34, 0.34, 0.94) * p * vec2(1.0, 1.75);
        float l = length(s), a = atan(s.y, s.x);
        float arm = pow(0.5 + 0.5 * cos(2.0 * a - 9.0 * sqrt(l) + u_time * 0.9), 2.2);
        float dust = arm * exp(-l * l * 2.6) * smoothstep(1.0, 0.75, l);
        f = -1.0;
        c = mix(rnd.w < 0.5 ? vec3(0.55, 0.45, 1.0) : vec3(1.0, 0.42, 0.78), vec3(1.0, 0.93, 0.80), exp(-l * l * 9.0));
        glow = 1.15 * dust + 1.0 * exp(-l * l * 26.0);
        vec2 g = floor(s * 11.0);
        glow += step(0.93, fract(sin(dot(g, vec2(12.99, 78.23))) * 43758.5)) * exp(-dot(fract(s * 11.0) - 0.5, fract(s * 11.0) - 0.5) * 30.0) * smoothstep(1.0, 0.5, l);
    } else if (v_kind == 47) { // magic orb
        f = 0.80 - r;
        vec3 own = rnd.w < 0.34 ? vec3(0.30, 0.85, 1.0) : rnd.w < 0.67 ? vec3(0.75, 0.42, 1.0) : vec3(1.0, 0.55, 0.30);
        float swirl = sin(p.x * 5.0 + sin(p.y * 4.0 + u_time * 1.3 + rnd.x * 6.0) * 1.8) * sin(p.y * 5.0 - u_time * 0.9);
        c = mix(own * 0.45, mix(own, vec3(1.0), 0.45), 0.5 + 0.5 * swirl);
        c = mix(c, own * 1.1, smoothstep(0.45, 0.80, r));
        bright = 0.9 * smoothstep(0.22, 0.05, length((p - vec2(-0.30, 0.36)) * vec2(1.0, 1.5))) + 0.25 * smoothstep(0.70, 0.79, r);
        glow = 0.42 * exp(-r * r * 1.9);
        solid = 0.86;
    } else if (v_kind == 48) { // crystal
        vec2 m = vec2(abs(p.x), p.y);
        f = min(side(m, vec2(0.40, 0.42), vec2(0.0, 0.96)), min(0.40 - m.x, side(m, vec2(0.0, -0.96), vec2(0.40, -0.40))));
        vec2 k = mat2(0.88, 0.47, -0.47, 0.88) * (p - vec2(0.42, -0.42));
        f = max(f, min(0.17 - abs(k.x), 0.42 - abs(k.y) - 0.6 * abs(k.x)));
        k = mat2(0.88, -0.47, 0.47, 0.88) * (p - vec2(-0.42, -0.50));
        f = max(f, min(0.14 - abs(k.x), 0.34 - abs(k.y) - 0.6 * abs(k.x)));
        vec3 own = rnd.w < 0.34 ? vec3(0.40, 0.90, 1.0) : rnd.w < 0.67 ? vec3(0.80, 0.45, 1.0) : vec3(0.45, 1.0, 0.72);
        c = mix(own, vec3(1.0), 0.18 + 0.35 * step(p.x, -0.06) + 0.15 * p.y);
        dark = 0.20 * step(0.13, p.x);
        bright = 0.7 * smoothstep(0.03, 0.0, abs(p.x + 0.06)) * step(abs(p.y), 0.8) + 0.5 * pow(abs(sin(u_time * 1.2 + rnd.x * 6.283)), 14.0);
        glow = 0.32 * exp(-r * r * 2.2);
    } else if (v_kind == 49) { // rune ring
        float a = angle + u_time * 0.5;
        f = max(0.030 - abs(r - 0.88), 0.022 - abs(r - 0.66));
        // Two triangles in it, and marks between the rings.
        for (int i = 0; i < 2; i++) {
            float t = float(i) * PI - u_time * 0.5;
            vec2 s = mat2(cos(t), -sin(t), sin(t), cos(t)) * p;
            float d = max(max(dot(s, vec2(0.866, 0.5)), dot(s, vec2(-0.866, 0.5))), -s.y);
            f = max(f, 0.020 - abs(d - 0.33));
        }
        float mark = abs(fract(a / (2.0 * PI) * 12.0) - 0.5);
        f = max(f, min(0.12 - mark * 0.9 - 0.06 * step(0.5, fract(a / (2.0 * PI) * 6.0)), 0.06 - abs(r - 0.77)));
        c = rnd.w < 0.5 ? vec3(1.0, 0.80, 0.36) : vec3(0.42, 0.82, 1.0);
        glow = 0.40 * exp(-pow((r - 0.77) / 0.22, 2.0)) + 0.30 * exp(-r * r * 12.0);
    } else if (v_kind == 50) { // angel wings
        vec2 s = vec2(abs(p.x), p.y);
        f = -1.0;
        for (int i = 0; i < 6; i++) {
            float k = float(i);
            float a = 1.28 - k * 0.33;
            vec2 d = vec2(cos(a), sin(a));
            vec2 q = s - vec2(0.10, 0.16 - 0.05 * k);
            vec2 l = vec2(dot(q, d), dot(q, vec2(-d.y, d.x)));
            float len = 0.88 - 0.085 * k;
            l.y += 0.16 * l.x * l.x;
            f = max(f, ellipse(l - vec2(len * 0.5, 0.0), vec2(len * 0.5, 0.125)));
        }
        c = mix(vec3(0.82, 0.90, 1.0), vec3(1.0, 0.98, 0.92), smoothstep(0.9, 0.1, r));
        dark = 0.24 * smoothstep(0.05, 0.0, f);
        glow = 0.30 * exp(-dot(p, p) * 2.0);
    } else if (v_kind == 51) { // moon and star
        f = min(0.80 - length(p - vec2(-0.08, 0.0)), length(p - vec2(0.26, 0.12)) - 0.62);
        f = max(f, star(p - vec2(0.42, 0.10), 0.36, 0.45));
        c = mix(vec3(1.0, 0.70, 0.24), vec3(1.0, 0.88, 0.50), 0.5 + 0.5 * p.y);
        glow = 0.30 * exp(-r * r * 2.2);
    } else if (v_kind == 52) { // atom
        f = 0.15 - r;
        for (int i = 0; i < 3; i++) {
            float t = float(i) * PI / 3.0;
            vec2 s = mat2(cos(t), -sin(t), sin(t), cos(t)) * p;
            float l = length(s / vec2(0.92, 0.34));
            f = max(f, 0.026 - abs(l - 1.0) * 0.36);
            float e = u_time * (1.6 + 0.3 * float(i)) + float(i) * 2.1;
            f = max(f, 0.085 - length(s - vec2(0.92 * cos(e), 0.34 * sin(e))));
        }
        c = mix(vec3(1.0), hue(0.45 + 0.4 * rnd.w), smoothstep(0.05, 0.30, r) * 0.75);
        glow = 0.45 * exp(-r * r * 9.0);
    } else if (v_kind == 53) { // phoenix feather
        float x = p.x - 0.26 * (p.y * p.y - 0.4);
        float y = clamp((p.y + 0.62) / 1.54, 0.0, 1.0);
        f = max(0.34 * pow(sin(PI * pow(y, 0.62)), 0.8) - abs(x) - (p.y < -0.62 || p.y > 0.92 ? 1.0 : 0.0), min(0.03 - abs(x), p.y + 0.97));
        f -= 0.10 * abs(sin((p.y - abs(x) * 1.6) * 15.0)) * smoothstep(0.08, 0.30, abs(x));
        c = mix(vec3(1.0, 0.86, 0.30), vec3(1.0, 0.26, 0.05), smoothstep(-0.5, 0.8, p.y + 0.25 * sin(u_time * 3.0 + p.y * 5.0)));
        vec2 e = (p - vec2(0.02, 0.42)) * vec2(1.6, 1.0);
        c = mix(c, vec3(0.30, 0.75, 1.0), smoothstep(0.19, 0.12, length(e)));
        bright = 0.75 * smoothstep(0.03, 0.0, abs(x)) * step(p.y, 0.4) + 0.8 * smoothstep(0.09, 0.04, length(e));
        glow = 0.42 * exp(-r * r * 2.4);
    } else if (v_kind == 54) { // infinity
        vec2 s = vec2(abs(p.x) - 0.46, p.y);
        float a = atan(p.y, abs(p.x) - 0.46);
        f = 0.105 - abs(length(s * vec2(1.0, 1.15)) - 0.36);
        f = max(f, p.x * p.y > 0.0 ? line(p, vec2(-0.2, -0.24), vec2(0.2, 0.24), 0.10) : line(p, vec2(-0.2, 0.24), vec2(0.2, -0.24), 0.10));
        c = 0.35 + 0.65 * hue(0.12 * p.x + 0.15 * a / PI + rnd.w + 0.06 * u_time);
        glow = 0.26 * exp(-r * r * 2.6);
    } else if (v_kind == 55) { // shuriken
        float a = mod(angle + PI / 4.0, PI / 2.0) - PI / 4.0;
        vec2 s = r * vec2(sin(a), cos(a));
        f = min(side(s, vec2(0.30, 0.20), vec2(0.06, 0.95)), side(s, vec2(0.06, 0.95), vec2(-0.20, 0.10)));
        f = min(max(f, 0.30 - r), r - 0.13);
        c = mix(vec3(0.62, 0.70, 0.84), vec3(0.94, 0.97, 1.0), step(s.x, 0.02));
        bright = 0.6 * smoothstep(0.05, 0.0, f) * step(0.0, f);
        solid = 0.97;
    } else if (v_kind == 56) { // lotus
        f = -1.0;
        c = vec3(1.0, 0.62, 0.80);
        for (int i = 0; i < 7; i++) {
            float k = float(i < 4 ? i * 2 - 3 : (i - 4) * 2 - 2) * (i < 4 ? 0.42 : 0.40);
            vec2 q = mat2(cos(k), sin(k), -sin(k), cos(k)) * (p - vec2(0.0, -0.52));
            float len = i < 4 ? 1.16 : 1.02;
            float y = clamp(q.y / len, 0.0, 1.0);
            float leaf = q.y < 0.0 || q.y > len ? -0.05 - abs(q.x) - max(-q.y, q.y - len) : 0.30 * pow(sin(PI * pow(y, 0.85)), 0.85) - abs(q.x);
            f = max(f, leaf);
            if (leaf > 0.0) {
                float edge = smoothstep(0.045, 0.0, leaf);
                c = leaf > 0.0 ? mix(mix(vec3(1.0, 0.93, 0.80), i < 4 ? vec3(0.90, 0.36, 0.66) : vec3(1.0, 0.62, 0.82), y), vec3(1.0), 0.5 * edge) : c;
            }
        }
        glow = 0.34 * exp(-dot(p + vec2(0.0, 0.2), p + vec2(0.0, 0.2)) * 2.6);
    }
    return mix(-1.0, f, step(max(abs(p.x), abs(p.y)), 1.06));
}

float deep(vec2 p, vec4 rnd) {
    vec3 c;
    float dark, bright, glow, solid;
    return piece(p, rnd, c, dark, bright, glow, solid);
}

mat2 turn(float a) {
    return mat2(cos(a), -sin(a), sin(a), cos(a));
}

void main() {
    vec2 q = abs(v_px - (u_clip.xy + u_clip.zw) * 0.5) - (u_clip.zw - u_clip.xy) * 0.5 + u_radius;
    float inside = clamp(0.5 - length(max(q, 0.0)) - min(max(q.x, q.y), 0.0) + u_radius, 0.0, 1.0);
    if (inside <= 0.0) {
        discard;
    }
    vec2 p = v_p;
    vec2 beam = vec2(0.0);
    if (v_head.x > 0.0) {
        float low = -1.0 + v_head.x * 1.3;
        beam = tail_light(v_p, low, v_head.x, v_rand);
        p = turn(v_head.y) * (vec2(v_p.x, v_p.y - low) / v_head.x);
        p.x /= v_head.z;
    }
    float r = length(p);
    vec4 rnd = v_rand;
    vec2 px = dFdx(p), py = dFdy(p);
    if (r > 1.3 && beam.x + beam.y < 0.002 && v_kind != 36) {
        discard;
    }
    if (v_kind == 36) {
        // (Which of those at and after `u_owns.z`, out of `u_owns.w`.)
        float cell = u_owns.z + min(floor(rnd.w * u_owns.x), u_owns.x - 1.0);
        vec4 c = texture(u_own, vec2((cell + 0.5 + p.x * 0.49) / u_owns.w, 0.5 - p.y * 0.49));
        if (u_owns.y > 0.5) {
            // (Read as light: back to the colours as the window has them.)
            c.rgb = mix(c.rgb * 12.92, 1.055 * pow(max(c.rgb, 0.0), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c.rgb));
        }
        c *= step(max(abs(p.x), abs(p.y)), 1.0);
        // Light in the picture's own colour: what is at its middle.
        vec4 own = vec4(0.0);
        for (int i = 0; i < 5; i++) {
            vec2 at = 0.34 * vec2(i == 1 ? 1.0 : i == 2 ? -1.0 : 0.0, i == 3 ? 1.0 : i == 4 ? -1.0 : 0.0);
            own += texture(u_own, vec2((cell + 0.5 + at.x * 0.49) / u_owns.w, 0.5 - at.y * 0.49));
        }
        vec3 light = own.rgb / max(own.a, 0.05);
        if (u_owns.y > 0.5) {
            light = mix(light * 12.92, 1.055 * pow(max(light, 0.0), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, light));
        }
        light = light / max(max(light.r, max(light.g, light.b)), 0.3);
        float halo = 0.6 * beam.x + beam.y + (u_show.x > 0.5 ? 0.50 * exp(-r * r * 2.6) : 0.0);
        o_color = (c + vec4(light * halo, halo * 0.25) * (1.0 - c.a)) * (u_alpha * inside * v_near);
        return;
    }
    vec3 c;
    float dark, bright, glow, solid;
    float f = piece(p, rnd, c, dark, bright, glow, solid);
    // (Its light ends in a circle.)
    float round = smoothstep(1.28, 0.70, r);
    glow *= round;
    float soft = max(fwidth(v_p.x), fwidth(v_p.y)) * (v_head.x > 0.0 ? 0.9 / v_head.x : 0.9) + 0.001;
    float shape = smoothstep(-soft, soft, f);
    float grey = dot(c, vec3(0.299, 0.587, 0.114));
    if (u_color.a > 0.5) {
        c = u_color.rgb * (0.62 + 0.5 * grey);
    } else {
        // Deep colours: next to light, pale ones look like paper.
        c = clamp(mix(vec3(grey), c, 1.28), 0.0, 1.0);
    }
    vec3 lit = u_color.a > 0.5 ? u_color.rgb : c / max(max(c.r, max(c.g, c.b)), 0.35);
    // (Rain is light already.)
    float style = v_kind == 5 ? 0.0 : u_show.x;
    // (Those that are thin, or only light, have no sides.)
    bool thin = v_kind == 4 || v_kind == 5 || v_kind == 9 || v_kind == 10 || v_kind == 11 || v_kind == 34 || v_kind == 45 || v_kind == 46;
    float shine = 0.0;
    if (!thin && f > -0.03) {
        // Round like glass: `f` is how deep a place is, so its slope is where
        // the surface there looks.
        // (Its middle is flat.)
        vec2 slope = f < 0.24 ? vec2(deep(p + vec2(0.012, 0.0), rnd), deep(p + vec2(0.0, 0.012), rnd)) - f : vec2(0.0);
        // As the window sees it, however the piece is turned.
        slope = vec2(dot(slope, px), dot(slope, py));
        slope /= max(length(slope), 1e-5);
        float depth = clamp(f / 0.24, 0.0, 1.0);
        vec3 n = normalize(vec3(-slope * (1.0 - depth), 0.30 + depth));
        float light = dot(n, normalize(vec3(-0.45, 0.75, 0.55)));
        // Its shaded side is its own colour, deeper, never grey.
        c = mix(pow(c, vec3(1.15, 1.75, 1.45)) * 0.80, c, smoothstep(-0.55, 0.60, light));
        c += c * 0.30 * smoothstep(0.45, 1.0, light);
        // Light that went through it gathers on the far side.
        c += lit * 0.22 * smoothstep(0.10, 0.85, -light) * (1.0 - depth);
        shine = 0.85 * pow(max(dot(n, normalize(vec3(-0.28, 0.46, 1.05))), 0.0), 40.0) * (1.0 - depth * 0.72);
    }
    c *= 0.93 + 0.13 * p.y;
    c = c * (1.0 - dark);
    c = mix(c, vec3(1.0), clamp(bright + shine * (1.0 - dark), 0.0, 1.0));
    float a = shape * clamp(solid + bright + shine, 0.0, 1.0);
    if (style > 1.5) {
        // A tube of light along the outline, and little of what is in it.
        float tube = 1.0 - smoothstep(0.018, 0.018 + soft * 2.0 + 0.02, abs(f - 0.03));
        a = max(0.16 * a, 0.95 * tube);
        c = mix(lit, vec3(1.0), 0.55 * tube);
        glow = 0.6 * glow + 0.75 * exp(-abs(f - 0.03) * 13.0) * round * step(-0.6, f);
    } else if (style > 0.5) {
        // A thin bright rim, and a halo in its colour.
        c = mix(c, mix(lit, vec3(1.0), 0.45), 0.55 * smoothstep(0.055, 0.0, f) * shape);
        glow += (0.40 * exp(max(f, -1.0) * 9.0) + 0.16 * exp(max(f, -1.0) * 3.2)) * (1.0 - shape) * round * step(-0.95, f);
    }
    vec4 piece = vec4(clamp(c, 0.0, 1.0) * a, a);
    // (Light only adds.)
    vec3 around = (u_color.a > 0.5 ? u_color.rgb : style > 0.5 ? lit : c) * glow;
    around += lit * beam.x * 0.78 + mix(lit, vec3(1.0), 0.72) * beam.y;
    piece = piece + vec4(around, (glow + beam.x) * 0.25) * (1.0 - a);
    o_color = piece * (u_alpha * inside * v_near);
}
