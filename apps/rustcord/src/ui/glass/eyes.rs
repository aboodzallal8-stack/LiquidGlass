//! What a picture is of, worked out on this computer: OpenAI's CLIP (ViT-B/32,
//! MIT licence), which puts pictures and words in one space, so that things that
//! mean the same lie near each other. The picture never leaves the computer.
//!
//! Only the half that sees pictures is run, by the few lines below rather than a
//! whole library for models. The words were put in that space beforehand
//! (`assets/glass/words.bin`, see `tools/glass_words.py`). The weights are got
//! once, when somebody asks for it, and are known by their SHA-256.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The weights, in whole numbers of 8 bits.
pub const URL: &str = "https://huggingface.co/Xenova/clip-vit-base-patch32/resolve/d15189d7028b43f1d3e65039190477f6af591c2a/onnx/vision_model_quantized.onnx";
pub const SIZE: usize = 89_117_001;
pub const SHA256: &str = "583fd1110a514667812fee7d684952aaf82a99b959760c8d7dca7e0ab9839299";

/// How many numbers say what a picture is of.
pub const DIM: usize = 512;
/// A direction in that space, of length 1: the nearer to 1 the product of two,
/// the more alike they are.
pub type Gist = Arc<[f32]>;

const WIDE: usize = 768;
const LAYERS: usize = 12;
const HEADS: usize = 12;
/// 7 by 7 pieces of the picture, and one for all of it.
const PIECES: usize = 50;
const SIDE: usize = 224;
const PIECE: usize = 32;

pub fn file() -> Option<PathBuf> {
    Some(crate::paths::config_dir()?.join("glass-eyes.onnx"))
}

pub fn here() -> bool {
    file().is_some_and(|f| f.metadata().is_ok_and(|m| m.len() == SIZE as u64))
}

pub fn alike(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// `v` at length 1.
pub fn level(mut v: Vec<f32>) -> Gist {
    let long = alike(&v, &v).sqrt().max(1e-6);
    v.iter_mut().for_each(|x| *x /= long);
    v.into()
}

// ---- the file ----------------------------------------------------------------

/// One field of a protocol buffer: its number, and what is in it (a number
/// itself is read as its place in the file).
fn fields(b: &[u8], mut at: Range<usize>) -> Option<Vec<(u64, Range<usize>, u64)>> {
    let number = |at: &mut Range<usize>| -> Option<u64> {
        let mut n = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = *b.get(at.next()?)?;
            n |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Some(n);
            }
        }
        None
    };
    let mut out = Vec::new();
    while !at.is_empty() {
        let key = number(&mut at)?;
        let (range, value) = match key & 7 {
            0 => (0..0, number(&mut at)?),
            wire => {
                let long = match wire {
                    1 => 8,
                    2 => usize::try_from(number(&mut at)?).ok()?,
                    5 => 4,
                    _ => return None,
                };
                let end = at.start.checked_add(long).filter(|e| *e <= at.end)?;
                let range = at.start..end;
                at.start = end;
                (range, 0)
            }
        };
        out.push((key >> 3, range, value));
    }
    Some(out)
}

/// Weights as they are in the file: `value = (stored - zero) * scale`, both of
/// them one for all or one for each column.
struct Packed {
    at: Range<usize>,
    signed: bool,
    scale: Vec<f32>,
    zero: Vec<f32>,
}

impl Packed {
    /// Row after row, as numbers with a point.
    fn open(&self, b: &[u8], out: &mut Vec<f32>) {
        out.clear();
        let each = self.scale.len();
        for row in b[self.at.clone()].chunks_exact(if each == 1 { WIDE } else { each }) {
            let value = |v: u8| if self.signed { f32::from(v as i8) } else { f32::from(v) };
            if each == 1 {
                out.extend(row.iter().map(|v| (value(*v) - self.zero[0]) * self.scale[0]));
            } else {
                out.extend(row.iter().zip(self.scale.iter().zip(&self.zero)).map(|(v, (s, z))| (value(*v) - z) * s));
            }
        }
    }
}

struct Layer {
    norm: [[Vec<f32>; 2]; 2],
    /// Query, key, value, out, and the two of the part after them.
    packed: [Packed; 6],
    plus: [Vec<f32>; 6],
}

pub struct Eyes {
    b: Vec<u8>,
    piece: Packed,
    place: Vec<f32>,
    whole: Vec<f32>,
    first: [Vec<f32>; 2],
    last: [Vec<f32>; 2],
    layers: Vec<Layer>,
    out: Packed,
}

impl Eyes {
    fn read(b: Vec<u8>) -> Option<Self> {
        struct Tensor {
            kind: u64,
            raw: Range<usize>,
            floats: Vec<f32>,
            whole: Vec<f32>,
        }
        let graph = fields(&b, 0..b.len())?.into_iter().find(|f| f.0 == 7)?.1;
        let mut all = HashMap::new();
        for (_, at, _) in fields(&b, graph)?.into_iter().filter(|f| f.0 == 5) {
            let mut t = Tensor { kind: 0, raw: 0..0, floats: Vec::new(), whole: Vec::new() };
            let mut name = String::new();
            for (n, at, value) in fields(&b, at)? {
                match n {
                    2 => t.kind = value,
                    4 => t.floats.extend(b[at].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))),
                    // (Packed one after another, each below 0 in ten bytes.)
                    5 if at.is_empty() => t.whole.push(value as i64 as f32),
                    5 => {
                        let mut n = 0u64;
                        let mut shift = 0;
                        for byte in &b[at] {
                            n |= u64::from(byte & 0x7f).checked_shl(shift).unwrap_or(0);
                            shift += 7;
                            if *byte < 0x80 {
                                t.whole.push(n as i64 as f32);
                                (n, shift) = (0, 0);
                            }
                        }
                    }
                    8 => name = std::str::from_utf8(&b[at]).ok()?.to_owned(),
                    9 => t.raw = at,
                    _ => {}
                }
            }
            all.insert(name, t);
        }
        let floats = |name: &str| -> Option<Vec<f32>> {
            let t = all.get(name)?;
            Some(if t.floats.is_empty() { b[t.raw.clone()].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() } else { t.floats.clone() })
        };
        let packed = |name: &str, size: usize| -> Option<Packed> {
            let t = all.get(&format!("{name}_quantized"))?;
            let signed = t.kind == 3;
            let scale = floats(&format!("{name}_scale"))?;
            let z = all.get(&format!("{name}_zero_point"))?;
            let zero: Vec<f32> = if z.whole.is_empty() { b[z.raw.clone()].iter().map(|v| if signed { f32::from(*v as i8) } else { f32::from(*v) }).collect() } else { z.whole.clone() };
            (t.raw.len() == size && !scale.is_empty() && scale.len() == zero.len()).then(|| Packed { at: t.raw.clone(), signed, scale, zero })
        };
        let of = |name: &str, long: usize| floats(&format!("vision_model.{name}")).filter(|v| v.len() == long);
        let norm = |name: &str| Some([of(&format!("{name}.weight"), WIDE)?, of(&format!("{name}.bias"), WIDE)?]);

        // The matrices have only numbers for names, in the order they are used.
        let mut numbers: Vec<u32> = all.keys().filter_map(|k| k.strip_prefix("onnx::MatMul_")?.strip_suffix("_quantized")?.parse().ok()).collect();
        numbers.sort_unstable();
        if numbers.len() != LAYERS * 6 + 1 {
            return None;
        }
        let matrix = |i: usize, size: usize| packed(&format!("onnx::MatMul_{}", numbers[i]), size);
        let layers = (0..LAYERS).map(|l| {
            let name = |part: &str| format!("encoder.layers.{l}.{part}");
            let m = |i: usize| matrix(l * 6 + i, if i < 4 { WIDE * WIDE } else { WIDE * WIDE * 4 });
            let plus = |part: &str, long: usize| of(&name(&format!("{part}.bias")), long);
            Some(Layer {
                norm: [norm(&name("layer_norm1"))?, norm(&name("layer_norm2"))?],
                packed: [m(0)?, m(1)?, m(2)?, m(3)?, m(4)?, m(5)?],
                plus: [plus("self_attn.q_proj", WIDE)?, plus("self_attn.k_proj", WIDE)?, plus("self_attn.v_proj", WIDE)?, plus("self_attn.out_proj", WIDE)?, plus("mlp.fc1", WIDE * 4)?, plus("mlp.fc2", WIDE)?],
            })
        });
        let layers = layers.collect::<Option<Vec<_>>>()?;
        let mut place = Vec::new();
        packed("vision_model.embeddings.position_embedding.weight", PIECES * WIDE)?.open(&b, &mut place);
        let piece = packed("vision_model.embeddings.patch_embedding.weight", WIDE * 3 * PIECE * PIECE).filter(|p| p.scale.len() == 1)?;
        let (whole, first, last, out) = (of("embeddings.class_embedding", WIDE)?, norm("pre_layrnorm")?, norm("post_layernorm")?, matrix(LAYERS * 6, WIDE * DIM)?);
        Some(Self { piece, place, whole, first, last, layers, out, b })
    }

    /// What a picture is of.
    fn look(&self, picture: &image::RgbImage) -> Gist {
        // Its middle, as the model learnt to see.
        const MEAN: [f32; 3] = [0.481_454_66, 0.457_827_5, 0.408_210_73];
        const SPREAD: [f32; 3] = [0.268_629_54, 0.261_302_58, 0.275_777_11];
        let square = image::imageops::resize(&middle(picture), SIDE as u32, SIDE as u32, image::imageops::FilterType::CatmullRom);
        let across = SIDE / PIECE;
        let mut pixels = vec![0.0; (PIECES - 1) * 3 * PIECE * PIECE];
        for (x, y, p) in square.enumerate_pixels() {
            let (x, y) = (x as usize, y as usize);
            let piece = y / PIECE * across + x / PIECE;
            for c in 0..3 {
                pixels[((piece * 3 + c) * PIECE + y % PIECE) * PIECE + x % PIECE] = (f32::from(p[c]) / 255.0 - MEAN[c]) / SPREAD[c];
            }
        }
        let mut w = Vec::new();
        self.piece.open(&self.b, &mut w);
        let mut x = self.whole.clone();
        x.resize(PIECES * WIDE, 0.0);
        // (Those weights lie the other way round: a row for each of the 768.)
        product(PIECES - 1, 3 * PIECE * PIECE, WIDE, &pixels, &w, true, &mut x[WIDE..]);
        x.iter_mut().zip(&self.place).for_each(|(x, p)| *x += p);
        normal(&mut x, &self.first);

        for layer in &self.layers {
            let run = |i: usize, input: &[f32], w: &mut Vec<f32>| {
                layer.packed[i].open(&self.b, w);
                let to = layer.plus[i].len();
                let mut out = vec![0.0; PIECES * to];
                product(PIECES, input.len() / PIECES, to, input, w, false, &mut out);
                out.chunks_exact_mut(to).for_each(|row| row.iter_mut().zip(&layer.plus[i]).for_each(|(o, b)| *o += b));
                out
            };
            let mut y = x.clone();
            normal(&mut y, &layer.norm[0]);
            let [q, k, v] = [0, 1, 2].map(|i| run(i, &y, &mut w));
            let y = run(3, &attend(&q, &k, &v), &mut w);
            x.iter_mut().zip(&y).for_each(|(x, y)| *x += y);
            let mut y = x.clone();
            normal(&mut y, &layer.norm[1]);
            let mut y = run(4, &y, &mut w);
            y.iter_mut().for_each(|v| *v /= 1.0 + (-1.702 * *v).exp());
            let y = run(5, &y, &mut w);
            x.iter_mut().zip(&y).for_each(|(x, y)| *x += y);
        }
        x.truncate(WIDE);
        normal(&mut x, &self.last);
        self.out.open(&self.b, &mut w);
        let mut out = vec![0.0; DIM];
        product(1, WIDE, DIM, &x, &w, false, &mut out);
        level(out)
    }
}

fn middle(p: &image::RgbImage) -> image::RgbImage {
    let side = p.width().min(p.height()).max(1);
    image::imageops::crop_imm(p, (p.width() - side.min(p.width())) / 2, (p.height() - side.min(p.height())) / 2, side, side).to_image()
}

/// `out` = `a` (`rows` by `mid`) times `b` (`mid` by `cols`; `turned`: `cols` by `mid`).
fn product(rows: usize, mid: usize, cols: usize, a: &[f32], b: &[f32], turned: bool, out: &mut [f32]) {
    assert!(a.len() == rows * mid && b.len() == mid * cols && out.len() == rows * cols);
    let (down, right) = if turned { (1, mid as isize) } else { (cols as isize, 1) };
    // SAFETY: the lengths are what is read and written, as was just checked.
    unsafe { matrixmultiply::sgemm(rows, mid, cols, 1.0, a.as_ptr(), mid as isize, 1, b.as_ptr(), down, right, 0.0, out.as_mut_ptr(), cols as isize, 1) }
}

fn normal(x: &mut [f32], [weight, bias]: &[Vec<f32>; 2]) {
    for row in x.chunks_exact_mut(WIDE) {
        let mean = row.iter().sum::<f32>() / WIDE as f32;
        let spread = (row.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / WIDE as f32 + 1e-5).sqrt();
        row.iter_mut().zip(weight.iter().zip(bias)).for_each(|(v, (w, b))| *v = (*v - mean) / spread * w + b);
    }
}

/// Each piece takes from the others what matters to it, twelve ways at once.
fn attend(q: &[f32], k: &[f32], v: &[f32]) -> Vec<f32> {
    let each = WIDE / HEADS;
    let part = |m: &[f32], head: usize| -> Vec<f32> { m.chunks_exact(WIDE).flat_map(|row| row[head * each..][..each].iter().copied()).collect() };
    let mut out = vec![0.0; PIECES * WIDE];
    let (mut near, mut took) = (vec![0.0; PIECES * PIECES], vec![0.0; PIECES * each]);
    for head in 0..HEADS {
        product(PIECES, each, PIECES, &part(q, head), &part(k, head), true, &mut near);
        for row in near.chunks_exact_mut(PIECES) {
            let most = row.iter().copied().fold(f32::MIN, f32::max);
            row.iter_mut().for_each(|v| *v = ((*v - most) / (each as f32).sqrt()).exp());
            let sum: f32 = row.iter().sum();
            row.iter_mut().for_each(|v| *v /= sum);
        }
        product(PIECES, PIECES, each, &near, &part(v, head), false, &mut took);
        for (to, from) in out.chunks_exact_mut(WIDE).zip(took.chunks_exact(each)) {
            to[head * each..][..each].copy_from_slice(from);
        }
    }
    out
}

// ---- words ---------------------------------------------------------------------

/// The words that are known, with where each lies; kinds of them in groups, of
/// which a picture gets the best few.
struct Words {
    all: Vec<(&'static str, u8, Gist)>,
    /// The same words in Arabic, which people type whatever the page is in.
    arabic: Vec<String>,
}

fn known() -> &'static Words {
    static WORDS: std::sync::OnceLock<Words> = std::sync::OnceLock::new();
    WORDS.get_or_init(|| {
        let names = include_str!("../../../assets/glass/words.txt").lines().filter_map(|l| l.split_once('\t'));
        let places = include_bytes!("../../../assets/glass/words.bin").chunks_exact(DIM);
        let all: Vec<_> = names.zip(places).map(|((group, word), at)| (word, group.parse().unwrap_or(0), level(at.iter().map(|v| f32::from(*v as i8)).collect()))).collect();
        let arabic = crate::i18n::within("ar", || all.iter().map(|w| crate::i18n::tr(w.0).trim_start_matches('\u{202b}').to_lowercase()).collect());
        Words { all, arabic }
    })
}

#[cfg(test)]
pub fn names() -> impl Iterator<Item = &'static str> {
    known().all.iter().map(|w| w.0)
}

/// What is in a picture, in words that people search for: what it is first.
pub fn words(sense: &[f32]) -> Vec<&'static str> {
    let mut out = Vec::new();
    for group in 0..=known().all.iter().map(|w| w.1).max().unwrap_or(0) {
        let mut all: Vec<(f32, &str)> = known().all.iter().filter(|w| w.1 == group).map(|w| (alike(&w.2, sense), w.0)).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mean = all.iter().map(|a| a.0).sum::<f32>() / all.len().max(1) as f32;
        // (One that stands out from the others of its kind; a second only if it
        // is as sure.)
        let Some(best) = all.first().map(|a| a.0).filter(|b| b - mean > if group == 1 { 0.045 } else { 0.03 }) else { continue };
        out.extend(all.iter().take(2).filter(|a| best - a.0 < 0.008).map(|a| a.1));
    }
    out
}

/// Where a picture is, in at most two words to search for ("field", "sky"):
/// what a banner beside it should show too.
pub fn scenery(sense: &[f32]) -> Vec<&'static str> {
    let mut all: Vec<(f32, &str)> = known().all.iter().filter(|w| w.1 == 2).map(|w| (alike(&w.2, sense), w.0)).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.truncate(2);
    all.into_iter().map(|a| a.1).collect()
}

/// What was typed as a place among the pictures, if any of it is known. What
/// follows a "-" isn't wanted.
pub fn meant(typed: &str) -> Option<Gist> {
    let typed = format!(" {} ", typed.to_lowercase());
    let mut sum = vec![0.0; DIM];
    let mut any = false;
    for ((word, _, at), arabic) in known().all.iter().zip(&known().arabic) {
        let there = [*word, arabic].iter().any(|w| typed.contains(&format!(" {w} ")));
        let not = [*word, arabic].iter().any(|w| typed.contains(&format!(" -{w} ")));
        if there || not {
            any = true;
            let k = if there { 1.0 } else { -0.7 };
            sum.iter_mut().zip(at.iter()).for_each(|(s, a)| *s += a * k);
        }
    }
    any.then(|| level(sum))
}

// ---- looking ---------------------------------------------------------------------

static OPEN: Mutex<Option<(Arc<Eyes>, Instant)>> = Mutex::new(None);

/// What `picture` is of. Reads the weights the first time (a second or so);
/// not for the thread that draws.
pub fn look(picture: &image::RgbImage) -> Option<Gist> {
    let eyes = {
        let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
        let eyes = match open.take() {
            Some((eyes, _)) => eyes,
            None => {
                let b = std::fs::read(file()?).ok().filter(|b| b.len() == SIZE)?;
                Arc::new(Eyes::read(b)?)
            }
        };
        *open = Some((eyes.clone(), Instant::now()));
        eyes
    };
    Some(eyes.look(picture))
}

/// How many pictures are looked at at once: half of the computer stays free.
pub fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4)
}

/// Gives the memory back (90 MB) once nothing was looked at for a while.
pub fn rest() {
    if let Ok(mut open) = OPEN.try_lock() {
        if open.as_ref().is_some_and(|o| o.1.elapsed() > Duration::from_secs(60)) {
            *open = None;
        }
    }
}

/// Keeps the weights that were got, if they are the right ones.
pub fn keep(bytes: &[u8]) -> Result<(), String> {
    use sha2::Digest;
    let sum: String = sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    if sum != SHA256 {
        return Err("what arrived isn't the model that was asked for".into());
    }
    let to = file().ok_or("there is no folder for it")?;
    let part = to.with_extension("part");
    std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, &to)).map_err(|e| e.to_string())
}

// ---- pictures of this computer -------------------------------------------------

/// Bigger files aren't read, and no more pictures of one folder.
const MOST_BYTES: u64 = 40 << 20;
const MOST_FILES: usize = 4000;

pub fn read_picture(path: &Path) -> Result<Vec<u8>, String> {
    if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > MOST_BYTES {
        return Err(format!("it is over {} MB", MOST_BYTES >> 20));
    }
    std::fs::read(path).map_err(|e| e.to_string())
}

/// The pictures under `at`, those of its own first. (No hidden folders, and no
/// links: they can lead round in a circle.)
fn pictures(at: &Path, deep: u8, out: &mut Vec<PathBuf>) {
    let mut under = Vec::new();
    let mut all: Vec<_> = std::fs::read_dir(at).into_iter().flatten().flatten().collect();
    all.sort_by_key(std::fs::DirEntry::file_name);
    for e in all {
        let (path, kind) = (e.path(), e.file_type());
        if out.len() >= MOST_FILES || e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if kind.as_ref().is_ok_and(std::fs::FileType::is_dir) {
            under.push(path);
        } else if kind.is_ok_and(|k| k.is_file()) && path.extension().and_then(|x| x.to_str()).is_some_and(|x| ["png", "jpg", "jpeg", "webp", "gif", "bmp"].iter().any(|k| x.eq_ignore_ascii_case(k))) {
            out.push(path);
        }
    }
    if deep > 0 {
        under.iter().for_each(|u| pictures(u, deep - 1, out));
    }
}

/// What was seen before: each picture's address and when it was last changed.
type Before = HashMap<(String, u64), Vec<i8>>;

fn seen_file() -> Option<PathBuf> {
    Some(crate::paths::config_dir()?.join("glass-pictures.bin"))
}

/// (One after another: how long the address is, it, when, and `DIM` bytes.)
fn read_before(b: &[u8]) -> Before {
    let mut out = Before::new();
    let mut rest = b;
    while let Some((long, more)) = rest.split_first_chunk::<4>() {
        let long = u32::from_le_bytes(*long) as usize;
        let Some((name, more)) = more.split_at_checked(long) else { break };
        let Some((when, more)) = more.split_first_chunk::<8>() else { break };
        let Some((at, more)) = more.split_at_checked(DIM) else { break };
        let Ok(name) = std::str::from_utf8(name) else { break };
        out.insert((name.to_owned(), u64::from_le_bytes(*when)), at.iter().map(|v| *v as i8).collect());
        rest = more;
    }
    out
}

fn write_before(all: &Before) -> Vec<u8> {
    let mut out = Vec::with_capacity(all.len() * (DIM + 100));
    for ((name, when), at) in all {
        out.extend((name.len() as u32).to_le_bytes());
        out.extend(name.as_bytes());
        out.extend(when.to_le_bytes());
        out.extend(at.iter().map(|v| *v as u8));
    }
    out
}

/// Looks at every picture in a folder, and says so a few at a time. What was seen
/// once is known the next time.
pub fn folder(at: &Path, say: impl Fn(usize, Vec<(String, Gist)>, bool) + Sync) {
    let mut all = Vec::new();
    pictures(at, 6, &mut all);
    let before = seen_file().and_then(|f| std::fs::read(f).ok()).map(|b| read_before(&b)).unwrap_or_default();
    let (many, next, now) = (all.len(), AtomicUsize::new(0), Mutex::new((Before::new(), Vec::new(), Instant::now())));
    say(many, Vec::new(), false);
    std::thread::scope(|s| {
        for _ in 0..cores() {
            s.spawn(|| {
                while let Some(path) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let when = path.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                    let url = format!("{}{}", super::net::LOCAL, path.display());
                    let key = (url, when);
                    let at = before.get(&key).cloned().or_else(|| {
                        let picture = crate::net_images::decode_limited(&read_picture(path).ok()?).ok()?;
                        let sense = look(&picture.thumbnail(448, 448).to_rgb8())?;
                        let most = sense.iter().fold(1e-6_f32, |m, v| m.max(v.abs()));
                        Some(sense.iter().map(|v| (v / most * 127.0).round() as i8).collect())
                    });
                    let Some(at) = at else { continue };
                    let mut now = now.lock().unwrap_or_else(PoisonError::into_inner);
                    now.1.push((key.0.clone(), level(at.iter().map(|v| f32::from(*v)).collect())));
                    now.0.insert(key, at);
                    if now.2.elapsed() > Duration::from_millis(400) {
                        now.2 = Instant::now();
                        let more = std::mem::take(&mut now.1);
                        say(many, more, false);
                    }
                }
            });
        }
    });
    let (seen, more, _) = now.into_inner().unwrap_or_else(PoisonError::into_inner);
    say(many, more, true);
    // (Other folders' stay, as long as their pictures do.)
    let mut keep = before;
    keep.retain(|k, _| k.0.strip_prefix(super::net::LOCAL).is_some_and(|p| Path::new(p).is_file()));
    keep.extend(seen);
    if let Some(Err(e)) = seen_file().map(|f| std::fs::write(f, write_before(&keep))) {
        log::warn!("liquid glass: what was seen wasn't kept: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_seen_is_known_again() {
        let mut all = Before::new();
        all.insert(("file:///a é.png".into(), 7), (0..DIM).map(|i| i as i8).collect());
        all.insert(("file:///b.png".into(), u64::MAX), vec![-128; DIM]);
        let b = write_before(&all);
        assert_eq!(read_before(&b), all);
        // A file that was cut off gives what is whole in it.
        assert_eq!(read_before(&b[..b.len() - 1]).len(), 1);
        assert!(read_before(&[0xff; 9]).is_empty());
    }

    #[test]
    fn a_folder_is_gone_through_with_what_is_under_it() {
        let dir = std::env::temp_dir().join(format!("glass-folder-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("in/.hidden")).unwrap();
        for f in ["b.PNG", "a.jpg", "notes.txt", "in/c.webp", "in/.hidden/d.png"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let mut all = Vec::new();
        pictures(&dir, 6, &mut all);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(all.iter().map(|p| p.strip_prefix(&dir).unwrap().to_str().unwrap().replace('\\', "/")).collect::<Vec<_>>(), ["a.jpg", "b.PNG", "in/c.webp"]);
    }

    #[test]
    fn a_broken_file_is_no_model() {
        for b in [&b""[..], b"\x3a\xff\xff\xff\xff\x0f", b"\x3a\x02\x2a\x00", &[0xff; 40]] {
            assert!(Eyes::read(b.to_vec()).is_none());
        }
        assert!(keep(b"something else").is_err());
    }

    #[test]
    fn words_are_found_in_what_is_typed() {
        let blue = meant("a Blue hair girl").unwrap();
        assert!(alike(&blue, &meant("blue hair").unwrap()) > alike(&blue, &meant("car").unwrap()));
        assert!(meant("zzz qqq").is_none());
        assert_eq!(meant("قطار"), meant("train"));
        assert!(alike(&meant("car -red").unwrap(), &meant("red").unwrap()) < alike(&meant("car").unwrap(), &meant("red").unwrap()));
        assert!(words(&meant("cat").unwrap()).contains(&"cat"));
    }

    /// `GLASS_EYES=<model> GLASS_EYES_SEE=<picture>`: the first numbers, to be
    /// compared with those of another program.
    #[test]
    #[ignore = "needs the weights"]
    fn it_sees_what_others_see() {
        let eyes = Eyes::read(std::fs::read(std::env::var("GLASS_EYES").unwrap()).unwrap()).unwrap();
        for p in std::env::var("GLASS_EYES_SEE").unwrap().split(':') {
            let picture = image::open(p).unwrap().to_rgb8();
            let t = Instant::now();
            let s = eyes.look(&picture);
            println!("SEEN {p} {:?} {:?} {}", t.elapsed(), words(&s), s.iter().map(|v| format!("{v:.5}")).collect::<Vec<_>>().join(","));
        }
    }
}
