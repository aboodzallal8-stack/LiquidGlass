//! An avatar's dominant colour, the way Discord's web client picks the
//! banner colour for a profile with no banner or accent colour: every 10th
//! pixel (skipping see-through and near-white ones), median-cut quantised to
//! 5 colours (the "quantize" / Color Thief MMCQ algorithm), then the colour of
//! the box with the largest pixel count × volume.
//!
//! Game and Spotify invites in chat are shaded with the first two colours of
//! their picture the same way, darkened until white text reads on them.

use std::collections::HashMap;
use std::sync::Mutex;

const SIGBITS: u32 = 5;
const RSHIFT: u32 = 8 - SIGBITS;
const MAX_ITERATIONS: usize = 1000;
const FRACT_BY_POPULATIONS: f64 = 0.75;

fn index(r: usize, g: usize, b: usize) -> usize {
    (r << (2 * SIGBITS)) + (g << SIGBITS) + b
}

#[derive(Clone, Debug)]
struct VBox {
    r1: usize,
    r2: usize,
    g1: usize,
    g2: usize,
    b1: usize,
    b2: usize,
    count: u64,
}

impl VBox {
    fn new(r1: usize, r2: usize, g1: usize, g2: usize, b1: usize, b2: usize, histo: &[u64]) -> Self {
        let mut v = VBox { r1, r2, g1, g2, b1, b2, count: 0 };
        v.count = v.recount(histo);
        v
    }

    fn recount(&self, histo: &[u64]) -> u64 {
        let mut n = 0;
        for r in self.r1..=self.r2 {
            for g in self.g1..=self.g2 {
                for b in self.b1..=self.b2 {
                    n += histo[index(r, g, b)];
                }
            }
        }
        n
    }

    fn volume(&self) -> u64 {
        ((self.r2 - self.r1 + 1) * (self.g2 - self.g1 + 1) * (self.b2 - self.b1 + 1)) as u64
    }

    fn avg(&self, histo: &[u64]) -> [u8; 3] {
        let mult = (1u64 << RSHIFT) as f64;
        let (mut tot, mut rs, mut gs, mut bs) = (0.0, 0.0, 0.0, 0.0);
        for r in self.r1..=self.r2 {
            for g in self.g1..=self.g2 {
                for b in self.b1..=self.b2 {
                    let h = histo[index(r, g, b)] as f64;
                    tot += h;
                    rs += h * (r as f64 + 0.5) * mult;
                    gs += h * (g as f64 + 0.5) * mult;
                    bs += h * (b as f64 + 0.5) * mult;
                }
            }
        }
        if tot > 0.0 {
            [(rs / tot) as u8, (gs / tot) as u8, (bs / tot) as u8]
        } else {
            let m = |a: usize, b: usize| (mult * (a + b + 1) as f64 / 2.0) as u8;
            [m(self.r1, self.r2), m(self.g1, self.g2), m(self.b1, self.b2)]
        }
    }
}

/// Split a box at the median of its widest side (quantize.js's medianCutApply).
fn median_cut(histo: &[u64], vbox: &VBox) -> Option<(VBox, Option<VBox>)> {
    if vbox.count == 0 {
        return None;
    }
    if vbox.count == 1 {
        return Some((vbox.clone(), None));
    }
    let rw = vbox.r2 - vbox.r1 + 1;
    let gw = vbox.g2 - vbox.g1 + 1;
    let bw = vbox.b2 - vbox.b1 + 1;
    let maxw = rw.max(gw).max(bw);
    // 0 = red, 1 = green, 2 = blue
    let axis = if maxw == rw { 0 } else if maxw == gw { 1 } else { 2 };
    let (lo, hi) = match axis {
        0 => (vbox.r1, vbox.r2),
        1 => (vbox.g1, vbox.g2),
        _ => (vbox.b1, vbox.b2),
    };
    let mut partial = vec![0u64; 1 << SIGBITS];
    let mut total = 0u64;
    for i in lo..=hi {
        let mut sum = 0;
        match axis {
            0 => {
                for g in vbox.g1..=vbox.g2 {
                    for b in vbox.b1..=vbox.b2 {
                        sum += histo[index(i, g, b)];
                    }
                }
            }
            1 => {
                for r in vbox.r1..=vbox.r2 {
                    for b in vbox.b1..=vbox.b2 {
                        sum += histo[index(r, i, b)];
                    }
                }
            }
            _ => {
                for r in vbox.r1..=vbox.r2 {
                    for g in vbox.g1..=vbox.g2 {
                        sum += histo[index(r, g, i)];
                    }
                }
            }
        }
        total += sum;
        partial[i] = total;
    }
    let lookahead = |i: usize| total - partial[i];
    for i in lo..=hi {
        if partial[i] as f64 > total as f64 / 2.0 {
            let left = i - lo;
            let right = hi - i;
            let mut d2 = if left <= right { (hi as i64 - 1).min((i as f64 + right as f64 / 2.0) as i64) } else { (lo as i64).max((i as f64 - 1.0 - left as f64 / 2.0) as i64) };
            d2 = d2.max(lo as i64);
            let mut d2 = d2 as usize;
            // Avoid empty boxes.
            while d2 < hi && partial[d2] == 0 {
                d2 += 1;
            }
            let mut count2 = lookahead(d2);
            while count2 == 0 && d2 > lo && partial[d2 - 1] != 0 {
                d2 -= 1;
                count2 = lookahead(d2);
            }
            let (mut a, mut b) = (vbox.clone(), vbox.clone());
            match axis {
                0 => {
                    a.r2 = d2;
                    b.r1 = d2 + 1;
                }
                1 => {
                    a.g2 = d2;
                    b.g1 = d2 + 1;
                }
                _ => {
                    a.b2 = d2;
                    b.b1 = d2 + 1;
                }
            }
            a.count = a.recount(histo);
            let b = if b.r1 <= b.r2 && b.g1 <= b.g2 && b.b1 <= b.b2 {
                b.count = b.recount(histo);
                Some(b)
            } else {
                None
            };
            return Some((a, b));
        }
    }
    None
}

/// Split boxes (largest first by `key`) until there are `target` of them.
fn iterate(boxes: &mut Vec<VBox>, histo: &[u64], target: f64, key: fn(&VBox) -> u64) {
    let mut ncolors = boxes.len();
    let mut niters = 0;
    while niters < MAX_ITERATIONS {
        if ncolors as f64 >= target {
            return;
        }
        niters += 1;
        boxes.sort_by_key(key);
        let Some(vbox) = boxes.pop() else { return };
        if vbox.count == 0 {
            boxes.push(vbox);
            niters += 1;
            continue;
        }
        let Some((a, b)) = median_cut(histo, &vbox) else { return };
        boxes.push(a);
        if let Some(b) = b {
            boxes.push(b);
            ncolors += 1;
        }
    }
}

/// The colours of `pixels` (RGB), largest box first (quantize.js's palette()).
fn quantize(pixels: &[[u8; 3]], max_colors: usize) -> Vec<[u8; 3]> {
    if pixels.is_empty() || !(2..=256).contains(&max_colors) {
        return Vec::new();
    }
    let mut histo = vec![0u64; 1 << (3 * SIGBITS)];
    let (mut rmin, mut rmax, mut gmin, mut gmax, mut bmin, mut bmax) = (usize::MAX, 0, usize::MAX, 0, usize::MAX, 0);
    for p in pixels {
        let (r, g, b) = ((p[0] >> RSHIFT) as usize, (p[1] >> RSHIFT) as usize, (p[2] >> RSHIFT) as usize);
        histo[index(r, g, b)] += 1;
        rmin = rmin.min(r);
        rmax = rmax.max(r);
        gmin = gmin.min(g);
        gmax = gmax.max(g);
        bmin = bmin.min(b);
        bmax = bmax.max(b);
    }
    let mut boxes = vec![VBox::new(rmin, rmax, gmin, gmax, bmin, bmax, &histo)];
    iterate(&mut boxes, &histo, FRACT_BY_POPULATIONS * max_colors as f64, |v| v.count);
    iterate(&mut boxes, &histo, max_colors as f64, |v| v.count * v.volume());
    boxes.sort_by_key(|v| v.count * v.volume());
    boxes.iter().rev().map(|v| v.avg(&histo)).collect()
}

/// The colours of an RGBA image, largest first: every 10th pixel that isn't
/// see-through or near white, quantised to 5.
fn colours(rgba: &[u8], width: usize, height: usize) -> Vec<[u8; 3]> {
    let total = width * height;
    let mut px = Vec::with_capacity(total / 10 + 1);
    let mut i = 0;
    while i < total {
        let o = i * 4;
        if o + 3 < rgba.len() {
            let (r, g, b, a) = (rgba[o], rgba[o + 1], rgba[o + 2], rgba[o + 3]);
            if a >= 125 && !(r > 250 && g > 250 && b > 250) {
                px.push([r, g, b]);
            }
        }
        i += 10;
    }
    quantize(&px, 5)
}

/// The dominant colour of an RGBA image (Discord's avatar palette, first colour).
#[cfg(test)]
fn dominant(rgba: &[u8], width: usize, height: usize) -> Option<[u8; 3]> {
    colours(rgba, width, height).first().copied()
}

/// An image's first two colours, as Discord's palette gives them: when it
/// has only one (or none: black), the second is made from the first.
pub fn pair(rgba: &[u8], width: usize, height: usize) -> [[u8; 3]; 2] {
    let c = colours(rgba, width, height);
    match c.as_slice() {
        [] => [[0, 0, 0], derived([0, 0, 0])],
        [one] => [*one, derived(*one)],
        [a, b, ..] => [*a, *b],
    }
}

/// The first of the three colours Discord makes from one (its hue turned a
/// quarter back, saturation at least 30 %, lightness kept off the ends).
fn derived(c: [u8; 3]) -> [u8; 3] {
    let (r, g, b) = (c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let mut h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d) % 6.0
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h = (60.0 * h).round();
    if h < 0.0 {
        h += 360.0;
    }
    let l = (max + min) / 2.0;
    let mut s = (100.0 * if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) } * 10.0).round() / 10.0;
    let mut l = (100.0 * l * 10.0).round() / 10.0;
    if s < 30.0 {
        s += 30.0;
    }
    if l > 80.0 {
        l -= 40.0;
    }
    if l < 20.0 {
        l += 15.0;
    }
    h -= 90.0;
    if h < 0.0 {
        h += 360.0;
    }
    let l = l / 100.0;
    let a = s * l.min(1.0 - l) / 100.0;
    let f = |n: f64| {
        let k = (n + h / 30.0) % 12.0;
        (255.0 * (l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0))).round().clamp(0.0, 255.0) as u8
    };
    [f(0.0), f(8.0), f(4.0)]
}

/// A card colour that white text reads on: darkened (CIE Lab lightness, 9
/// at a time, at most 7 times) until its brightness is 27.5 % or less.
pub fn for_white_text(mut c: [u8; 3]) -> [u8; 3] {
    let dark = |c: [u8; 3]| 1.0 - (0.299 * c[0] as f64 + 0.587 * c[1] as f64 + 0.114 * c[2] as f64) / 255.0;
    for _ in 1..8 {
        if dark(c) >= 0.725 {
            break;
        }
        let [l, a, b] = to_lab(c);
        c = from_lab([l - 9.0, a, b]);
    }
    c
}

const WHITE: [f64; 3] = [0.95047, 1.0, 1.08883];

/// Two colours that go together, taken from a picture's [`scheme`]: the colour
/// that stands out, and a partner for it. Where the picture's second colour is
/// too dull or too near the first, the partner is made by turning the first's
/// hue most of the way round, at a lightness and strength it carries well. So
/// the pair is always coordinated, whatever the picture.
pub fn harmonious([_, accent, second, _]: [[u8; 3]; 4]) -> [[u8; 3]; 2] {
    let (la, lb) = (to_lab(accent), to_lab(second));
    let chroma = |l: [f64; 3]| l[1].hypot(l[2]);
    let apart = (la[1] - lb[1]).hypot(la[2] - lb[2]);
    let partner = if chroma(lb) > 15.0 && apart > 24.0 {
        second
    } else {
        let angle = la[2].atan2(la[1]) + 2.618; // about 150 degrees
        let c = chroma(la).clamp(34.0, 70.0);
        from_lab([la[0].clamp(44.0, 72.0), c * angle.cos(), c * angle.sin()])
    };
    [accent, partner]
}

fn to_lab(c: [u8; 3]) -> [f64; 3] {
    let lin = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let f = |t: f64| if t > 0.008856452 { t.cbrt() } else { t / 0.12841855 + 0.137931034 };
    let x = f((0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / WHITE[0]);
    let y = f((0.2126729 * r + 0.7151522 * g + 0.072175 * b) / WHITE[1]);
    let z = f((0.0193339 * r + 0.119192 * g + 0.9503041 * b) / WHITE[2]);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

fn from_lab([l, a, b]: [f64; 3]) -> [u8; 3] {
    let y = (l + 16.0) / 116.0;
    let (x, z) = (y + a / 500.0, y - b / 200.0);
    let f = |t: f64| if t > 0.206896552 { t * t * t } else { 0.12841855 * (t - 0.137931034) };
    let (x, y, z) = (WHITE[0] * f(x), WHITE[1] * f(y), WHITE[2] * f(z));
    let gamma = |v: f64| {
        let v = if v <= 0.00304 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (255.0 * v).round().clamp(0.0, 255.0) as u8
    };
    [
        gamma(3.2404542 * x - 1.5371385 * y - 0.4985314 * z),
        gamma(-0.969266 * x + 1.8760108 * y + 0.041556 * z),
        gamma(0.0556434 * x - 0.2040259 * y + 1.0572252 * z),
    ]
}

/// A picture's own colours, as the eye groups them (k-means in CIE Lab): a dark
/// ground, what stands out in it, what goes with that, and its light. What is in
/// the middle and what is colourful counts for more than a plain edge.
pub fn scheme(rgba: &[u8], width: usize, height: usize) -> [[u8; 3]; 4] {
    let total = width * height;
    let step = (total as f64 / 6000.0).sqrt().max(1.0) as usize;
    let mut points: Vec<([f64; 3], f64)> = Vec::new();
    for y in (0..height).step_by(step) {
        for x in (0..width).step_by(step) {
            let Some([r, g, b, a]) = rgba.get((y * width + x) * 4..).and_then(|p| p.first_chunk::<4>()).copied() else { continue };
            if a < 125 {
                continue;
            }
            let lab = to_lab([r, g, b]);
            let (dx, dy) = (x as f64 / width as f64 - 0.5, y as f64 / height as f64 - 0.45);
            let middle = 0.45 + (-(dx * dx + dy * dy) * 7.0).exp();
            points.push((lab, middle * (0.6 + lab[1].hypot(lab[2]) / 60.0)));
        }
    }
    let whole: f64 = points.iter().map(|p| p.1).sum();
    if whole <= 0.0 {
        return [[16, 17, 24], [120, 126, 150], [160, 166, 190], [225, 228, 238]];
    }
    let far = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2) * if i == 0 { 0.5 } else { 1.0 }).sum::<f64>();
    // The first group is the average; each next one starts where the ones before
    // fit worst.
    let mut groups: Vec<[f64; 3]> = vec![std::array::from_fn(|i| points.iter().map(|p| p.0[i] * p.1).sum::<f64>() / whole)];
    while groups.len() < 7 {
        let misfit = |p: &([f64; 3], f64)| groups.iter().map(|g| far(*g, p.0)).fold(f64::MAX, f64::min) * p.1.sqrt();
        let Some(worst) = points.iter().max_by(|a, b| misfit(a).total_cmp(&misfit(b))).filter(|p| misfit(p) > 25.0) else { break };
        groups.push(worst.0);
    }
    let mut share = vec![0.0; groups.len()];
    for _ in 0..12 {
        let mut sums = vec![([0.0; 3], 0.0); groups.len()];
        for (lab, w) in &points {
            let nearest = (0..groups.len()).min_by(|a, b| far(groups[*a], *lab).total_cmp(&far(groups[*b], *lab))).unwrap_or(0);
            (0..3).for_each(|i| sums[nearest].0[i] += lab[i] * w);
            sums[nearest].1 += w;
        }
        for (i, (sum, w)) in sums.into_iter().enumerate().filter(|s| s.1.1 > 0.0) {
            groups[i] = sum.map(|v| v / w);
            share[i] = w / whole;
        }
    }
    let all: Vec<([f64; 3], f64)> = groups.into_iter().zip(share).filter(|g| g.1 > 0.012).collect();
    let chroma = |c: [f64; 3]| c[1].hypot(c[2]);
    // Neither nearly black nor nearly white, and more than a speck.
    let stands_out = |g: &([f64; 3], f64)| (chroma(g.0) + 4.0) * g.1.powf(0.45) * (1.0 - ((g.0[0] - 58.0) / 60.0).powi(2)).max(0.08);
    let accent = all.iter().max_by(|a, b| stands_out(a).total_cmp(&stands_out(b))).map_or([50.0, 0.0, 0.0], |g| g.0);
    let differs = |g: &([f64; 3], f64)| (((g.0[1] - accent[1]).hypot(g.0[2] - accent[2])) + 0.35 * (g.0[0] - accent[0]).abs()) * g.1.powf(0.3) * (0.35 + chroma(g.0) / 60.0);
    let second = all.iter().filter(|g| far(g.0, accent) > 300.0 && g.0[0] > 20.0).max_by(|a, b| differs(a).total_cmp(&differs(b))).map(|g| g.0);
    // (One colour is all there is: the same, lighter.)
    let second = second.unwrap_or([if accent[0] > 60.0 { accent[0] - 24.0 } else { accent[0] + 24.0 }, accent[1] * 0.8, accent[2] * 0.8]);
    let dark = all.iter().filter(|g| g.1 > 0.03).min_by(|a, b| a.0[0].total_cmp(&b.0[0])).map_or(accent, |g| g.0);
    let light = all.iter().filter(|g| g.1 > 0.02).max_by(|a, b| a.0[0].total_cmp(&b.0[0])).map_or(accent, |g| g.0);
    // The same colour at a lightness it can be used at.
    let at = |c: [f64; 3], low: f64, high: f64, most: f64| {
        let k = (most / chroma(c).max(1e-6)).min(1.0);
        from_lab([c[0].clamp(low, high), c[1] * k, c[2] * k])
    };
    [at(dark, 5.0, 13.0, 16.0), at(accent, 42.0, 76.0, 110.0), at(second, 40.0, 82.0, 110.0), at(light, 78.0, 93.0, 40.0)]
}

/// How unlike the colours of two pictures are, 0 for the same: what stands out in
/// the one against both of the other's, then the rest.
pub fn apart(a: [[u8; 3]; 4], b: [[u8; 3]; 4]) -> f64 {
    let (a, b) = (a.map(to_lab), b.map(to_lab));
    let one = |x: [f64; 3], y: [f64; 3]| ((x[1] - y[1]).hypot(x[2] - y[2]) + 0.4 * (x[0] - y[0]).abs()) / 100.0;
    let straight = one(a[1], b[1]) + 0.5 * one(a[2], b[2]);
    let crossed = one(a[1], b[2]) + 0.5 * one(a[2], b[1]) + 0.08;
    straight.min(crossed) + 0.25 * one(a[0], b[0]) + 0.15 * one(a[3], b[3])
}

/// The colours of decoded avatars and invite pictures, by image address.
type Colours = ([[u8; 3]; 2], [[u8; 3]; 4]);

fn store() -> &'static Mutex<HashMap<String, Colours>> {
    static S: std::sync::OnceLock<Mutex<HashMap<String, Colours>>> = std::sync::OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Is this an avatar (whose colour profiles may want), a picture an invite
/// card may be shaded with (album art, a game's icon or asset), or a
/// server's splash (an application's page is shaded with its colour)?
pub fn wants(uri: &str) -> bool {
    uri.contains("/avatars/") || uri.starts_with("https://cdn.discordapp.com/splashes/") || uri.contains("/embed/avatars/") || uri.starts_with("https://i.scdn.co/image/") || uri.contains("/app-icons/") || uri.contains("/app-assets/")
}

/// Remembers the colours of a picture just decoded.
pub fn remember(uri: &str, rgba: &[u8], width: usize, height: usize) {
    let colours = (pair(rgba, width, height), scheme(rgba, width, height));
    if let Ok(mut s) = store().lock() {
        if s.len() > 512 {
            s.clear();
        }
        s.insert(uri.to_string(), colours);
    }
}

/// An avatar's dominant colour.
pub fn get(uri: &str) -> Option<[u8; 3]> {
    get_pair(uri).map(|p| p[0])
}

/// A picture's first two colours.
pub fn get_pair(uri: &str) -> Option<[[u8; 3]; 2]> {
    store().lock().ok().and_then(|s| s.get(uri).map(|c| c.0))
}

/// A picture's [`scheme`].
pub fn get_scheme(uri: &str) -> Option<[[u8; 3]; 4]> {
    store().lock().ok().and_then(|s| s.get(uri).map(|c| c.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of `size` squared, by what is at each place (0 to 1).
    fn drawn(size: usize, at: impl Fn(f32, f32) -> [u8; 3]) -> Vec<u8> {
        (0..size * size).flat_map(|i| { let [r, g, b] = at((i % size) as f32 / size as f32, (i / size) as f32 / size as f32); [r, g, b, 255] }).collect()
    }

    fn close(a: [u8; 3], b: [u8; 3]) -> bool {
        let (a, b) = (to_lab(a), to_lab(b));
        (a[1] - b[1]).hypot(a[2] - b[2]) < 16.0
    }

    #[test]
    fn a_pictures_own_colours_are_found_and_not_its_edge() {
        // A wide grey wall, a teal coat, orange hair: neither is the most common.
        let p = drawn(96, |x, y| if (x - 0.5).hypot(y - 0.25) < 0.14 { [240, 130, 30] } else if (x - 0.5).abs() < 0.2 && y > 0.4 { [20, 150, 150] } else { [120, 120, 124] });
        let s = scheme(&p, 96, 96);
        assert!((close(s[1], [240, 130, 30]) && close(s[2], [20, 150, 150])) || (close(s[2], [240, 130, 30]) && close(s[1], [20, 150, 150])), "{s:?}");
        assert!(s[0].iter().all(|v| *v < 48) && s[3].iter().map(|v| i32::from(*v)).sum::<i32>() > 500, "{s:?}");
        // Grey stays grey: no colour is made up.
        let s = scheme(&drawn(64, |x, _| [(x * 255.0) as u8; 3]), 64, 64);
        assert!(s.iter().all(|c| c.iter().max().unwrap() - c.iter().min().unwrap() < 12), "{s:?}");
        // One colour, with one of its own beside it.
        let s = scheme(&drawn(64, |_, _| [200, 30, 60]), 64, 64);
        assert!(close(s[1], [200, 30, 60]) && s[1] != s[2], "{s:?}");
        assert_eq!(scheme(&[], 0, 0), scheme(&[0; 16], 2, 2), "nothing to see");
    }

    #[test]
    fn alike_pictures_are_near_whichever_colour_comes_first() {
        let (blue, red) = ([[10, 12, 30], [60, 90, 220], [150, 90, 220], [220, 225, 250]], [[30, 8, 10], [220, 40, 50], [240, 150, 60], [250, 225, 220]]);
        assert!(apart(blue, blue) < 1e-9);
        assert!(apart(blue, [blue[0], blue[2], blue[1], blue[3]]) < 0.3 * apart(blue, red));
    }

    #[test]
    fn single_colour_image_is_that_colour() {
        let mut img = Vec::new();
        for _ in 0..(64 * 64) {
            img.extend_from_slice(&[149, 146, 153, 255]);
        }
        let c = dominant(&img, 64, 64).unwrap();
        // Quantised to 5 bits a channel: within one bucket of the input.
        assert!((c[0] as i32 - 149).abs() <= 8 && (c[1] as i32 - 146).abs() <= 8 && (c[2] as i32 - 153).abs() <= 8, "{c:?}");
    }

    #[test]
    fn biggest_area_wins() {
        // Three quarters dark red, a quarter blue: red-ish first.
        let mut img = Vec::new();
        for i in 0..(80 * 80) {
            img.extend_from_slice(if (i / 10) % 4 == 0 { &[20, 40, 220, 255] } else { &[150, 20, 20, 255] });
        }
        let c = dominant(&img, 80, 80).unwrap();
        assert!(c[0] > c[2], "{c:?}");
    }

    #[test]
    fn white_and_clear_pixels_are_skipped() {
        let mut img = Vec::new();
        for i in 0..(50 * 50) {
            img.extend_from_slice(if (i / 10) % 2 == 0 { &[255, 255, 255, 255] } else { &[10, 200, 10, 255] });
        }
        let c = dominant(&img, 50, 50).unwrap();
        assert!(c[1] > 150 && c[0] < 60, "{c:?}");
    }

    #[test]
    fn a_picture_with_no_colour_shades_as_discord_does() {
        // All white: nothing sampled, so black and Discord's dark purple.
        let img = [255u8; 4 * 20 * 20];
        assert_eq!(pair(&img, 20, 20), [[0, 0, 0], [38, 27, 50]]);
    }

    #[test]
    fn light_colours_are_darkened_for_white_text() {
        let c = for_white_text([250, 200, 120]);
        let luma = 0.299 * c[0] as f64 + 0.587 * c[1] as f64 + 0.114 * c[2] as f64;
        assert!(luma <= 0.275 * 255.0, "{c:?}");
        // Dark ones stay as they are.
        assert_eq!(for_white_text([20, 30, 40]), [20, 30, 40]);
        // Lab there and back is the same colour.
        assert_eq!(from_lab(to_lab([120, 64, 200])), [120, 64, 200]);
    }
}
