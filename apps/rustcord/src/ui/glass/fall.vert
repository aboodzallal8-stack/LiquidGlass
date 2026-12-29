// Petals, leaves, snow: each a square of two triangles, placed by its number
// and the time alone.
uniform vec4 u_quad;
uniform vec2 u_size;
uniform float u_time;
// A piece's half size (pixels), how fast they fall, wind (-1 to 1), and spin.
uniform vec4 u_way;
// How many there are and of how many kinds; and whether they fall (0), it's
// one as a sample (1) or they dance about the middle (2 and up, as `Dance`).
uniform ivec3 u_count;
uniform int u_kinds[57];
// How they are drawn, and whether each has a tail of light.
uniform vec2 u_show;
// The pointer (pixels), and how hard it pushes.
uniform vec3 u_pointer;
// Pixels a point, gusts of wind and depth, 0 to 1.
uniform vec3 u_more;
// The last click (pixels), how far its pieces are on their way (0 to 1), and
// whether everything goes up.
uniform vec4 u_burst;
out vec2 v_p;
out vec2 v_px;
flat out int v_kind;
flat out vec4 v_rand;
flat out float v_near;
// With a tail: how big the piece is in its square (0: no tail), and how it is
// turned in there.
flat out vec3 v_head;

float rand(float n) {
    return fract(sin(n * 91.3458 + 4.137) * 47453.5453);
}

void main() {
    int i = gl_VertexID / 6;
    int c = gl_VertexID % 6;
    vec2 corner = vec2(c == 1 || c == 2 || c == 4 ? 1.0 : -1.0, c == 2 || c == 4 || c == 5 ? 1.0 : -1.0);
    float n = float(i);
    vec4 r = vec4(rand(n), rand(n + 311.7), rand(n + 723.1), rand(n + 1291.3));
    int kind = u_kinds[i % max(u_count.y, 1)];
    vec2 size = u_quad.zw - u_quad.xy;
    // Bigger ones are nearer: they pass faster and show more.
    float near = mix(1.0, 0.3 + 1.4 * r.z, u_more.z);
    float half_size = u_way.x * near;
    v_near = clamp(0.35 + 0.8 * near, 0.0, 1.0);
    float turn = 0.0;
    float flip = 1.0;
    vec2 at;
    bool one = u_count.z == 1;
    bool rises = kind == 9 || kind == 11 || kind == 19 || kind == 20 || kind == 21 || kind == 33 || kind == 34 || kind == 42;
    // A shooting star: a star that always has its tail.
    bool comet = kind == 27;
    kind = comet ? 7 : kind;
    bool rain = kind == 5;
    rises = rises || (u_burst.w > 0.5 && !rain);
    // Those that keep upright only rock a little.
    bool upright = kind == 6 || kind == 9 || kind == 10 || kind == 11 || kind == 15 || kind == 16 || kind == 18 || (kind >= 19 && kind != 24 && kind != 30 && kind != 35 && kind != 39 && kind != 41 && kind != 45 && kind != 46 && kind != 49 && kind != 52 && kind != 55);
    bool tail = (u_show.y > 0.5 || comet) && !rain && u_count.z < 2 && (one || i < u_count.x);
    float down = 0.0;
    if (one) {
        half_size = u_way.x;
        v_near = 1.0;
        at = (u_quad.xy + u_quad.zw) * 0.5;
        turn = rain || tail ? 0.0 : 0.25 * sin(u_time * 1.3 + float(kind));
    } else if (u_count.z >= 2) {
        // Around somebody who talks.
        int dance = u_count.z - 2;
        float t = u_time * u_way.y;
        float place = float(i) / float(max(u_count.x, 1));
        float way = place * 6.283 + t * 0.8;
        float middle = min(size.x, size.y) * 0.5;
        float far = middle * (1.0 + 0.08 * sin(t * 3.1 + n * 1.7));
        half_size = u_way.x * (0.85 + 0.25 * sin(t * 4.3 + n * 2.4));
        turn = 0.35 * sin(t * 2.0 + n);
        v_near = 1.0;
        float k = fract(t * 0.6 + place + r.x * 0.2);
        vec2 off = vec2(0.0);
        if (dance == 1) { // flying off
            way = 6.283 * fract(r.y + 0.618 * floor(t * 0.6 + place + r.x * 0.2));
            far = middle * (0.80 + 0.62 * k);
            v_near = smoothstep(0.0, 0.12, k) * (1.0 - smoothstep(0.55, 1.0, k));
            half_size = u_way.x * (0.6 + 0.6 * k);
        } else if (dance == 2) { // in a spiral
            way = place * 6.283 * 2.0 + t * 1.4 + k * 6.283;
            far = middle * (0.82 + 0.50 * k);
            v_near = smoothstep(0.0, 0.15, k) * (1.0 - smoothstep(0.7, 1.0, k));
        } else if (dance == 3) { // rising
            way = 3.1416;
            far = 0.0;
            off = vec2((place - 0.5) * 2.5 * middle + 0.12 * middle * sin(t * 2.0 + n), middle * (1.25 - 2.5 * k));
            v_near = smoothstep(0.0, 0.2, k) * (1.0 - smoothstep(0.7, 1.0, k));
        } else if (dance == 4) { // bouncing
            way = place * 6.283;
            far = middle * (0.92 + 0.38 * abs(sin(t * 2.6 + n * 0.9)));
            turn = 0.0;
        } else if (dance == 5) { // swinging
            way = place * 6.283 + 0.55 * sin(t * 1.9);
            far = middle * 1.05;
            turn = 0.7 * sin(t * 1.9 + 0.8);
        }
        at = (u_quad.xy + u_quad.zw) * 0.5 + vec2(sin(way), -cos(way)) * far + off;
    } else if (i >= u_count.x) {
        // Thrown by a click: out fast, then down (or up).
        float age = u_burst.z;
        r = fract(r + dot(u_burst.xy, vec2(0.137, 0.271)));
        float way = (float(i - u_count.x) + r.x) / 14.0 * 6.283;
        float far = (50.0 + 110.0 * r.y) * u_more.x * (1.0 - exp(-age * 5.0));
        at = u_burst.xy + vec2(sin(way), cos(way)) * far + vec2(0.0, (rises ? -90.0 : 90.0) * u_more.x * age * age);
        half_size = min(u_way.x, 16.0 * u_more.x) * (0.55 + 0.6 * r.z) * smoothstep(0.0, 0.08, age);
        turn = upright ? (r.w - 0.5) * 0.9 : r.w * 6.283 + age * 4.0 * (r.y - 0.5);
        v_near = 1.0 - smoothstep(0.45, 1.0, age);
    } else {
        float margin = half_size * (tail ? 6.0 : 2.0);
        // Those with a tail cross the sky, as a shooting star does.
        float slant = u_way.z * 0.55 + (tail ? (u_way.z < 0.0 ? -0.30 : 0.30) : 0.0);
        float pace = (rain ? 0.75 : comet ? 0.16 : tail ? 0.11 : 0.05) * near * u_way.y;
        float way = r.x + u_time * pace;
        float round = floor(way);
        float y = fract(way);
        float sway = sin(u_time * (0.5 + r.w) + r.y * 6.283) * (rain || tail ? 0.0 : 26.0 + 30.0 * r.w) * (u_way.x / 11.0);
        // Gusts carry all of them, the near ones further.
        sway += (tail ? 0.35 : 1.0) * u_more.y * u_more.x * near * 46.0 * (sin(u_time * 0.41) + 0.7 * sin(u_time * 0.97 + 1.3) + 0.25 * sin(u_time * 2.3 + r.y * 2.0));
        // Where it starts differs each time round.
        float x = fract(r.y + round * 0.618 + (rain ? u_way.z * 0.12 : slant) * y);
        at = u_quad.xy + vec2(x * (size.x + 2.0 * margin) - margin + sway, (rises ? 1.0 - y : y) * (size.y + 2.0 * margin) - margin);
        if (rain) {
            turn = -atan(u_way.z * 0.12 * size.x, size.y);
            half_size *= 1.6;
        } else {
            float rock = sin(u_time * (0.7 + r.w) * u_way.w + r.x * 6.283);
            turn = upright ? 0.3 * rock * min(u_way.w, 1.0) : r.w * 6.283 + (r.y - 0.5) * u_time * 1.6 * u_way.w;
        }
        if (tail) {
            down = -atan(slant * (size.x + 2.0 * margin), size.y + 2.0 * margin);
            down = rises ? 3.14159 - down : down;
        }
        // Out of the pointer's way.
        vec2 off = at - u_pointer.xy;
        float reach = 150.0 * u_more.x;
        float close = max(1.0 - length(off) / reach, 0.0) * u_pointer.z;
        at += off / max(length(off), 1.0) * close * close * reach * 0.75 * near;
        turn += rain ? 0.0 : close * close * 1.6 * (r.y - 0.5);
        // Thin things turn over as they fall.
        if (kind == 0 || kind == 2 || kind == 3 || kind == 12) {
            flip = cos(u_time * (0.9 + 1.4 * r.y) * u_way.w + r.z * 6.283);
            flip = sign(flip + 0.0001) * (0.25 + 0.75 * abs(flip));
        }
    }
    // Fish look where they are going.
    if (kind == 22 && u_way.z < 0.0) {
        flip = -1.0;
    }
    // A bat's wings.
    if (kind == 43) {
        flip = 0.80 + 0.20 * sin(u_time * (9.0 + 4.0 * r.y) * (one ? 0.4 : 1.0) + r.x * 6.283);
    }
    if (kind == 15) {
        flip = 0.55 + 0.45 * abs(sin(u_time * (5.0 + 3.0 * r.y) * (one ? 0.6 : 1.0) + r.x * 6.283));
    }
    v_head = vec3(0.0);
    // (Room for the light around it.)
    float around = 1.3;
    if (tail) {
        // The tail follows the way down; the piece at its end turns as it likes.
        float big = one ? 1.9 : 5.0;
        v_head = vec3(1.0 / big, turn - down, flip);
        half_size *= one ? 1.0 : big;
        around = 1.0;
        turn = down;
        flip = 1.0;
    }
    // (A tail is narrow: nothing is drawn beside it.)
    vec2 room = corner * vec2(tail ? min(1.35 * v_head.x, 1.0) : around, around);
    vec2 q = room * vec2(flip, 1.0);
    q = mat2(cos(turn), sin(turn), -sin(turn), cos(turn)) * q;
    vec2 px = at + q * half_size;
    v_p = room * vec2(1.0, -1.0);
    v_px = px;
    v_kind = kind;
    v_rand = r;
    gl_Position = vec4(px.x / u_size.x * 2.0 - 1.0, 1.0 - px.y / u_size.y * 2.0, 0.0, 1.0);
}
