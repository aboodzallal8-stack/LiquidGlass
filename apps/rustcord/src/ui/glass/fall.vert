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
// How the pointer moves (screens a second, about), and how loud somebody talks.
uniform vec3 u_alive;
out vec2 v_p;
out vec2 v_px;
flat out int v_kind;
flat out vec4 v_rand;
flat out float v_near;
// How much the pointer touches it, and how far it is with what it does once: a
// splash, a stroke of lightning.
flat out vec2 v_does;
// (Drawn in their own ways while they fall: a stroke of lightning, a soft
// flake of snow, and a drop that has landed.)
const int STROKE = 57, FLAKE = 58, SPLASH = 59;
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
    // How wide it is for its height.
    float wide = 1.0;
    v_does = vec2(0.0);
    vec2 at;
    bool one = u_count.z == 1;
    bool rises = kind == 9 || kind == 11 || kind == 19 || kind == 20 || kind == 21 || kind == 33 || kind == 34 || kind == 42;
    bool comet = kind == 27;
    bool rain = kind == 5;
    rises = rises || (u_burst.w > 0.5 && !rain && !comet);
    // Those that keep upright only rock a little.
    bool upright = kind == 6 || kind == 9 || kind == 10 || kind == 11 || kind == 15 || kind == 16 || kind == 18 || (kind >= 19 && kind != 24 && kind != 30 && kind != 35 && kind != 39 && kind != 41 && kind != 45 && kind != 46 && kind != 49 && kind != 52 && kind != 55);
    // A shooting star is one already, and rain has none.
    bool tail = u_show.y > 0.5 && !comet && !rain && u_count.z < 2 && (one || i < u_count.x);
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
        if (kind == 26) {
            // One stroke, right where the click was.
            kind = STROKE;
            half_size = max(u_burst.y - u_quad.y, 1.0) * 0.5;
            at = vec2(u_burst.x, u_quad.y + half_size);
            turn = 0.0;
            wide = 0.35;
            v_does.y = age * 2.4;
            v_near = i - u_count.x < u_count.y && v_does.y < 1.0 ? 1.0 : 0.0;
        }
    } else if (kind == 26) {
        // Lightning: three at most, each every few seconds and never at once.
        int which = i / max(u_count.y, 1);
        float every = 5.5 + 3.0 * r.x;
        float way = u_time * clamp(u_way.y, 0.2, 1.3) / every + float(which) * 0.37 + r.y;
        kind = STROKE;
        v_does.y = fract(way) * every / 0.55;
        v_near = which < 3 && v_does.y < 1.0 ? 1.0 : 0.0;
        r = fract(r + floor(way) * vec4(0.618, 0.414, 0.732, 0.236));
        half_size = size.y * (0.28 + 0.20 * r.w);
        at = u_quad.xy + vec2(size.x * (0.06 + 0.88 * r.z), half_size);
        wide = 0.35;
    } else if (rain) {
        // Down fast to somewhere near the ground, and a small splash there.
        float way = r.x + u_time * (0.62 + 0.30 * r.w) * mix(0.75, 1.15, near * 0.6) * u_way.y;
        float y = fract(way);
        float x = fract(r.y + floor(way) * 0.618);
        float ground = 0.80 + 0.19 * r.z;
        float lean = u_way.z * 0.12 + 0.02 * u_more.y * sin(u_time * 0.7);
        float down = min(y / 0.88, 1.0);
        at = u_quad.xy + vec2((x * 1.2 - 0.1 + lean * down) * size.x, (down * 1.1 - 0.1) * ground * size.y);
        turn = -atan(lean * size.x, ground * size.y);
        half_size = u_way.x * (1.3 + 1.5 * near);
        wide = 0.12;
        v_near *= 0.85;
        // The pointer is an umbrella.
        float roof = 70.0 * u_more.x * min(u_pointer.z * 2.0, 1.0);
        float beside = at.x - u_pointer.x;
        float over = at.y - (u_pointer.y - 0.7 * sqrt(max(roof * roof - beside * beside, 0.0)));
        bool dry = abs(beside) < roof && over > 0.0;
        v_does.y = dry ? over / (90.0 * u_more.x) : max((y - 0.88) / 0.12, 0.0);
        if (v_does.y > 0.0) {
            kind = SPLASH;
            half_size = u_way.x * (0.5 + 0.7 * near);
            wide = 1.0;
            turn = 0.0;
            at.y -= dry ? over : 0.0;
            v_near *= v_does.y < 1.0 ? 1.0 : 0.0;
        }
    } else {
        float margin = half_size * 2.0;
        float pace = (comet ? 0.16 : tail ? 0.11 : 0.05) * near * u_way.y;
        float way = r.x + u_time * pace;
        float round = floor(way);
        float y = fract(way);
        float sway = sin(u_time * (0.5 + r.w) + r.y * 6.283) * (comet || tail ? 0.0 : 26.0 + 30.0 * r.w) * (u_way.x / 11.0);
        // Gusts carry all of them, the near ones further.
        sway += (tail ? 0.35 : 1.0) * u_more.y * u_more.x * near * 46.0 * (sin(u_time * 0.41) + 0.7 * sin(u_time * 0.97 + 1.3) + 0.25 * sin(u_time * 2.3 + r.y * 2.0));
        // Where it starts differs each time round.
        float x = fract(r.y + round * 0.618 + u_way.z * 0.55 * y);
        at = u_quad.xy + vec2(x * (size.x + 2.0 * margin) - margin + sway, (rises ? 1.0 - y : y) * (size.y + 2.0 * margin) - margin);
        float rock = sin(u_time * (0.7 + r.w) * u_way.w + r.x * 6.283);
        turn = upright ? 0.3 * rock * min(u_way.w, 1.0) : r.w * 6.283 + (r.y - 0.5) * u_time * 1.6 * u_way.w;
        if (kind == 4 && !tail) {
            // Snow is mostly soft flakes, and a crystal here and there.
            bool soft = r.w < 0.70;
            kind = soft ? FLAKE : kind;
            half_size *= soft ? 0.30 + 0.32 * r.x : 0.75 + 0.45 * r.x;
            at.x += 9.0 * u_more.x * sin(u_time * (0.9 + r.x) + r.z * 6.283);
        }
        if (comet) {
            turn = -atan(u_way.z * 0.55 * size.x, size.y);
        }
        if (tail) {
            down = -atan(u_way.z * 0.55 * size.x, size.y);
            down = rises ? 3.14159 - down : down;
        }
        // Out of the pointer's way.
        vec2 off = at - u_pointer.xy;
        float reach = 150.0 * u_more.x;
        float close = max(1.0 - length(off) / reach, 0.0) * u_pointer.z;
        at += off / max(length(off), 1.0) * close * close * reach * 0.75 * near;
        turn += comet ? 0.0 : close * close * 1.6 * (r.y - 0.5);
        // What the pointer does to those it touches: it drags them along and
        // round itself, and they light up and grow.
        float touch = max(1.0 - length(off) / (reach * 1.3), 0.0) * min(u_pointer.z * 2.0, 1.0);
        vec2 round_it = vec2(-off.y, off.x) / max(length(off), 1.0);
        float fast = min(length(u_alive.xy), 1.5);
        at += (u_alive.xy * 70.0 + round_it * fast * 34.0) * touch * touch * u_more.x * near;
        turn += touch * fast * (r.y - 0.5) * 3.0;
        if (kind == 10 || kind == 15) {
            // Fireflies and butterflies come to it, and fly around it.
            float way = u_time * (1.1 + r.w) + r.x * 6.283;
            vec2 to = u_pointer.xy + vec2(sin(way), cos(way * 1.3)) * (26.0 + 34.0 * r.y) * u_more.x;
            at = mix(at, to, smoothstep(0.05, 0.55, touch));
        }
        // Bubbles burst, snow melts.
        v_near *= kind == 9 ? 1.0 - smoothstep(0.62, 0.78, touch) : 1.0;
        half_size *= kind == 9 ? 1.0 + 0.5 * smoothstep(0.50, 0.78, touch) : kind == 4 || kind == FLAKE ? 1.0 - 0.85 * smoothstep(0.35, 0.9, touch) : 1.0 + 0.30 * touch;
        // A click is a wave that runs through all of them.
        vec2 from = at - u_burst.xy;
        float ring = (1.0 - exp(-2.6 * u_burst.z)) * 460.0 * u_more.x;
        float hit = exp(-pow((length(from) - ring) / (60.0 * u_more.x), 2.0)) * (1.0 - u_burst.z) * step(u_burst.z, 0.999);
        at += from / max(length(from), 1.0) * hit * 52.0 * u_more.x * near;
        turn += hit * 1.5 * (r.x - 0.5);
        // And they beat with a voice.
        half_size *= 1.0 + 0.45 * u_alive.z * (0.6 + 0.4 * r.y);
        v_does.x = max(touch, hit);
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
        flip = 0.72 + 0.28 * sin(u_time * (9.0 + 4.0 * r.y) * (one ? 0.4 : 1.0) + r.x * 6.283);
    }
    if (kind == 15) {
        flip = 0.35 + 0.65 * abs(sin(u_time * (5.0 + 3.0 * r.y) * (one ? 0.6 : 1.0) + r.x * 6.283));
    }
    v_head = vec3(0.0);
    if (tail) {
        // The tail follows the way down; the piece at its end turns as it likes.
        float big = one ? 1.7 : 3.4;
        v_head = vec3(1.0 / big, turn - down, flip);
        half_size *= one ? 1.0 : big;
        turn = down;
        flip = 1.0;
    }
    vec2 q = corner * vec2(flip * wide, 1.0);
    q = mat2(cos(turn), sin(turn), -sin(turn), cos(turn)) * q;
    vec2 px = at + q * half_size;
    v_p = corner * vec2(wide, -1.0);
    v_px = px;
    v_kind = kind;
    v_rand = r;
    gl_Position = vec4(px.x / u_size.x * 2.0 - 1.0, 1.0 - px.y / u_size.y * 2.0, 0.0, 1.0);
}
