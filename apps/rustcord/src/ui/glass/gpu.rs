//! The glass's OpenGL: a copy of what is drawn so far, blurred step by step
//! into its own smaller levels, and the shaders that draw with it.
//!
//! Everything here runs inside egui's paint callbacks. A callback is a value
//! made once and used again while nothing about it changes, so that a frame
//! which looks like the last one is still recognised as such and not drawn.

use eframe::egui::{self, Color32, Pos2, Rect};
use eframe::egui_glow::{CallbackFn, Painter};
use eframe::glow::{self, HasContext as _};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

/// The windows are drawn with an OpenGL that can do this (set as RustCord starts).
static USABLE: AtomicBool = AtomicBool::new(false);

pub fn usable() -> bool {
    USABLE.load(Relaxed)
}

static CTX: OnceLock<egui::Context> = OnceLock::new();

/// Whether this OpenGL has what the glass needs: 3.1, or ES 3.0.
pub fn look_at(ctx: &egui::Context, gl: Option<&Arc<glow::Context>>) {
    let _ = CTX.set(ctx.clone());
    let fits = gl.is_some_and(|gl| {
        let v = gl.version();
        if v.is_embedded { v.major >= 3 } else { (v.major, v.minor) >= (3, 1) }
    });
    USABLE.store(fits, Relaxed);
}

/// Which copy of the window a pane looks through.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Behind {
    /// The background alone, for all that lies in the main layer. Kept from
    /// frame to frame.
    Background,
    /// All that was drawn before the layer it is in.
    Drawn,
}

/// A piece of glass, in points.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pane {
    pub rect: Rect,
    pub rounding: egui::Rounding,
    pub tint: Color32,
    pub opacity: f32,
    pub tint2: Color32,
    pub gradient: f32,
    pub gradient_dir: egui::Vec2,
    pub light_dir: egui::Vec2,
    pub blur: f32,
    pub brightness: f32,
    pub saturation: f32,
    /// How much of it is there, 0 to 1 (as it fades in or out).
    pub presence: f32,
    pub reflection: f32,
    pub border: f32,
    pub refraction: f32,
    pub dispersion: f32,
    pub bevel: f32,
    pub glow_color: Color32,
    pub glow: f32,
    pub glow_size: f32,
    pub pulse: Pulse,
    pub follows: bool,
    pub gleams: bool,
    /// Only laid over what is there: a highlight.
    pub film: bool,
    pub gloss: f32,
    /// How much its edge and glow run through all colours.
    pub rainbow: f32,
}

/// What a pane's glow moves with.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Pulse {
    #[default]
    Still,
    Speaking,
    Microphone,
}

impl Pane {
    /// As the shader takes them (see the names at its top).
    fn uniforms(&self) -> [f32; 40] {
        let c = |c: Color32| [c.r(), c.g(), c.b()].map(|v| f32::from(v) / 255.0);
        let on = |b: bool| f32::from(u8::from(b));
        let (r, k, t, t2, g) = (self.rect, self.rounding, c(self.tint), c(self.tint2), c(self.glow_color));
        [
            r.left(), r.top(), r.width(), r.height(),
            k.nw, k.ne, k.sw, k.se,
            t[0], t[1], t[2], self.opacity,
            t2[0], t2[1], t2[2], self.gradient,
            self.gradient_dir.x, self.gradient_dir.y, self.light_dir.x, self.light_dir.y,
            self.blur, self.brightness, self.saturation, self.presence,
            self.reflection, self.border, self.refraction, self.dispersion,
            g[0], g[1], g[2], self.glow,
            self.glow_size, on(self.follows), on(self.gleams), on(self.film),
            self.pulse as u8 as f32, self.bevel, self.gloss, self.rainbow,
        ]
    }

    /// The pane with the light around it.
    pub fn reach(&self) -> Rect {
        self.rect.expand(1.0 + if self.glow > 0.0 { self.glow_size * 2.0 } else { 0.0 })
    }
}

/// How pieces go.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flight {
    Fall,
    /// One in the middle, to show what it looks like.
    Sample,
    /// Around the middle, as the shader counts [`super::model::Dance`].
    Dance(u8),
}

impl Flight {
    fn code(self) -> u32 {
        match self {
            Flight::Fall => 0,
            Flight::Sample => 1,
            Flight::Dance(d) => 2 + u32::from(d),
        }
    }
}

/// Pieces that fall over `area`, as far as `clip` shows them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fall {
    pub area: Rect,
    pub clip: Rect,
    pub rounding: f32,
    /// A bit for each kind, as `Piece::ALL` counts them.
    pub kinds: u64,
    pub count: u32,
    /// Half a piece's, in points.
    pub size: f32,
    pub speed: f32,
    pub wind: f32,
    pub spin: f32,
    pub opacity: f32,
    pub push: f32,
    pub gusts: f32,
    pub depth: f32,
    pub rise: bool,
    /// Clicks throw some around.
    pub burst: bool,
    pub color: Option<Color32>,
    /// Pictures among them: on which texture, how many are on it in all, and
    /// the first of these and how many.
    pub own: Option<(egui::TextureId, u32, u32, u32)>,
    pub flight: Flight,
    /// How they are drawn, as `Style` counts it; and with a tail of light.
    pub style: u8,
    pub trail: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op {
    /// The background, over `rect`: which scene (as the shader counts them),
    /// its brightness, colours and direction. `drifts`: it moves; and `tick`
    /// has windows drawn again that `video::keep_ticking` doesn't reach.
    Scene { rect: Rect, rounding: f32, scene: u8, brightness: f32, colors: [Color32; 4], dir: egui::Vec2, drifts: bool, tick: u32 },
    Fall(Fall),
    /// Keep what is drawn so far within `rect`, for the panes to come.
    /// `key`: the background's, which is only kept again when it changes.
    Keep { rect: Rect, behind: Behind, key: u64, divisor: u32 },
    Pane(Pane, Behind),
    /// Around the round picture `av` of somebody who talks: the effect (as the
    /// shader counts them), how far past it, and how much of it there is.
    Voice { av: Rect, reach: f32, effect: u8, color: Color32, strength: f32, speed: f32 },
}

impl Op {
    fn rect(&self) -> Rect {
        match self {
            Op::Scene { rect, .. } | Op::Keep { rect, .. } => *rect,
            Op::Fall(f) => f.clip,
            Op::Pane(p, _) => p.reach(),
            Op::Voice { av, reach, .. } => av.expand(*reach),
        }
    }

    /// What tells it from every other one.
    fn bits(&self) -> Vec<u32> {
        let flat = |r: &Rect| [r.min.x, r.min.y, r.max.x, r.max.y].map(f32::to_bits);
        match self {
            Op::Scene { rect, rounding, scene, brightness, colors, dir, drifts, tick } => {
                let rest = [rounding.to_bits(), u32::from(*scene) << 1 | u32::from(*drifts), *tick, brightness.to_bits(), dir.x.to_bits(), dir.y.to_bits()];
                flat(rect).into_iter().chain(rest).chain(colors.iter().map(|c| u32::from_le_bytes(c.to_array()))).collect()
            }
            Op::Fall(f) => {
                let rest = [f.rounding, f.size, f.speed, f.wind, f.spin, f.opacity, f.push, f.gusts, f.depth].map(f32::to_bits);
                let color = f.color.map_or(0, |c| u32::from_le_bytes(c.to_array()));
                flat(&f.area).into_iter().chain(flat(&f.clip)).chain(rest).chain([f.kinds as u32, (f.kinds >> 32) as u32, f.flight.code() << 2 | u32::from(f.rise) << 1 | u32::from(f.burst), f.count, color, super::hash(&f.own) as u32]).collect()
            }
            Op::Keep { rect, behind, key, divisor } => flat(rect).into_iter().chain([*behind as u32, *key as u32, (*key >> 32) as u32, *divisor]).collect(),
            Op::Voice { av, reach, effect, color, strength, speed } => flat(av).into_iter().chain([reach.to_bits(), speed.to_bits(), u32::from(*effect) | 1 << 16, u32::from_le_bytes(color.to_array()), strength.to_bits()]).collect(),
            Op::Pane(pane, behind) => pane.uniforms().into_iter().map(f32::to_bits).chain([*behind as u32]).collect(),
        }
    }
}

/// The callbacks of the last frame and this one, by what they do.
#[derive(Default)]
pub struct Callbacks {
    last: HashMap<u64, Arc<CallbackFn>>,
    now: HashMap<u64, Arc<CallbackFn>>,
}

impl Callbacks {
    /// The shape that does `op` in the window `window`. The same as in the
    /// last frame for the same.
    pub fn shape(&mut self, window: u64, op: Op) -> egui::Shape {
        let key = super::hash(&(window, op.bits()));
        let callback = self
            .now
            .entry(key)
            .or_insert_with(|| self.last.remove(&key).unwrap_or_else(|| Arc::new(CallbackFn::new(move |info, painter| run(&op, window, &info, painter)))))
            .clone();
        egui::Shape::Callback(egui::PaintCallback { rect: op.rect(), callback })
    }

    pub fn next_frame(&mut self) {
        self.last = std::mem::take(&mut self.now);
    }
}

/// What the shaders read as they draw rather than as the UI is laid out, so
/// that light can move without the UI running.
#[derive(Clone, Copy)]
pub struct Air {
    /// The window the pointer is in, and where.
    pub pointer: Option<(u64, Pos2)>,
    /// 1: time passes at its usual rate; 0: it stands still.
    pub rate: f32,
    /// In a call with the microphone on.
    pub listening: bool,
}

struct Lights {
    air: Air,
    time: f32,
    at: Option<Instant>,
    /// When each window was last drawn.
    drawn: Vec<(u64, Instant)>,
    /// Where the pointer's light is, and how strong: it trails the pointer.
    window: u64,
    pointer: Pos2,
    strength: f32,
    /// How fast it goes, in thousands of points a second.
    drift: egui::Vec2,
    level: f32,
    /// The last click that threw pieces: its window, where, and seconds since.
    burst: Option<(u64, Pos2, f32)>,
}

/// `u_kinds` in fall.vert.
const KINDS: usize = 57;

/// How long, in seconds, thrown pieces fly.
const BURST: f32 = 1.3;

static LIGHTS: Mutex<Lights> = Mutex::new(Lights { air: Air { pointer: None, rate: 0.0, listening: false }, time: 0.0, at: None, drawn: Vec::new(), window: 0, pointer: Pos2::ZERO, strength: 0.0, drift: egui::Vec2::ZERO, level: 0.0, burst: None });

fn lights() -> MutexGuard<'static, Lights> {
    LIGHTS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn set_air(air: Air) {
    lights().air = air;
}

/// Pieces fly around from `at`.
pub fn burst(window: u64, at: Pos2) {
    lights().burst = Some((window, at, 0.0));
}

/// How long ago, in ms, the window `window` was last drawn.
pub fn drawn_ago(window: u64) -> u64 {
    lights().drawn.iter().find(|d| d.0 == window).map_or(u64::MAX / 8, |d| d.1.elapsed().as_millis() as u64)
}

impl Lights {
    /// Goes on to this moment.
    fn step(&mut self, window: u64) {
        let now = Instant::now();
        // (Closed windows' go too.)
        self.drawn.retain(|d| d.0 != window && (now - d.1).as_secs() < 20);
        self.drawn.push((window, now));
        let dt = self.at.replace(now).map_or(0.0, |at| (now - at).as_secs_f32()).min(0.1);
        // (Kept small: a shader's floats are coarse far from zero.)
        self.time = (self.time + dt * self.air.rate) % 3600.0;
        if let Some(b) = &mut self.burst {
            b.2 += dt;
        }
        self.burst = self.burst.filter(|b| b.2 < BURST);
        let ease = |per_second: f32| 1.0 - (-dt * per_second).exp();
        match self.air.pointer {
            Some((window, at)) => {
                if self.strength < 0.02 || self.window != window {
                    (self.pointer, self.window) = (at, window);
                }
                let went = (at - self.pointer) * ease(22.0);
                self.pointer += went;
                self.drift += (went / dt.max(0.004) / 1000.0 - self.drift) * ease(10.0);
                self.strength += (1.0 - self.strength) * ease(9.0);
            }
            None => {
                self.strength -= self.strength * ease(6.0);
                self.drift -= self.drift * ease(6.0);
            }
        }
        let level = if self.air.listening { ((voice::call_input_level_db() + 60.0) / 45.0).clamp(0.0, 1.0) } else { 0.0 };
        self.level += (level - self.level) * ease(if level > self.level { 30.0 } else { 8.0 });
    }
}

/// A window's copy: a texture whose smaller levels are more and more blurred.
struct Snapshot {
    texture: glow::Texture,
    levels: Vec<glow::Framebuffer>,
    /// The first level's size, and the window's.
    size: [i32; 2],
    window: [u32; 2],
    divisor: u32,
    /// The background as it was kept: where, its key and the time then.
    kept: Vec<(Rect, u64, u32)>,
    used: Instant,
}

struct Program {
    program: glow::Program,
    uniforms: HashMap<&'static str, glow::UniformLocation>,
}

struct Gpu {
    shrink: Program,
    scene: Program,
    glass: Program,
    fall: Program,
    voice: Program,
    /// Core profiles draw nothing without one.
    vao: glow::VertexArray,
    copies: HashMap<(u64, Behind), Snapshot>,
}

enum State {
    New,
    Ready(Box<Gpu>),
}

static GPU: Mutex<State> = Mutex::new(State::New);

fn run(op: &Op, window: u64, info: &egui::PaintCallbackInfo, painter: &Painter) {
    if !usable() {
        return;
    }
    let gl = painter.gl();
    let mut state = GPU.lock().unwrap_or_else(PoisonError::into_inner);
    if let State::New = *state {
        match unsafe { Gpu::new(gl) } {
            Ok(gpu) => *state = State::Ready(Box::new(gpu)),
            Err(e) => return give_up(&e),
        }
    }
    let State::Ready(gpu) = &mut *state else { return };
    if let Op::Scene { .. } = op {
        lights().step(window);
    }
    if let Err(e) = unsafe {
        let own = match op {
            Op::Fall(Fall { own: Some((id, ..)), .. }) => painter.texture(*id).map(|t| (t, painter.srgb_textures())),
            _ => None,
        };
        gpu.run(gl, op, window, info, own)
    } {
        give_up(&e);
    }
}

/// The glass can't be drawn here: RustCord goes back to its plain look with
/// its next frame.
fn give_up(why: &str) {
    log::error!("liquid glass: {why}; switched off until RustCord restarts");
    USABLE.store(false, Relaxed);
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

impl Program {
    unsafe fn new(gl: &glow::Context, header: &str, vert: &str, frag: &str) -> Result<Self, String> {
        let program = gl.create_program()?;
        for (kind, source) in [(glow::VERTEX_SHADER, vert), (glow::FRAGMENT_SHADER, frag)] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, &format!("{header}{source}"));
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(format!("a shader didn't compile: {}", gl.get_shader_info_log(shader)));
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(format!("the shaders didn't link: {}", gl.get_program_info_log(program)));
        }
        const NAMES: [&str; 26] = ["u_alive", "u_show", "u_own", "u_owns", "u_burst", "u_more", "u_way", "u_count", "u_kinds", "u_clip", "u_alpha", "u_color", "u_quad", "u_size", "u_back", "u_texel", "u_time", "u_colors", "u_scene", "u_ppp", "u_radius", "u_pointer", "u_level", "u_scale", "u_levels", "u"];
        let uniforms = NAMES.into_iter().filter_map(|n| Some((n, gl.get_uniform_location(program, n)?))).collect();
        Ok(Self { program, uniforms })
    }

    fn at(&self, name: &str) -> Option<&glow::UniformLocation> {
        self.uniforms.get(name)
    }
}

impl Gpu {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let header = if gl.version().is_embedded { "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;\n" } else { "#version 140\n" };
        let quad = include_str!("quad.vert");
        Ok(Self {
            shrink: Program::new(gl, header, quad, include_str!("shrink.frag"))?,
            scene: Program::new(gl, header, quad, include_str!("scene.frag"))?,
            glass: Program::new(gl, header, quad, include_str!("glass.frag"))?,
            fall: Program::new(gl, header, include_str!("fall.vert"), include_str!("fall.frag"))?,
            voice: Program::new(gl, header, quad, include_str!("voice.frag"))?,
            vao: gl.create_vertex_array()?,
            copies: HashMap::new(),
        })
    }

    /// (egui's painter sets its own state again after a callback, except the
    /// framebuffer.)
    unsafe fn run(&mut self, gl: &glow::Context, op: &Op, window: u64, info: &egui::PaintCallbackInfo, own: Option<(glow::Texture, bool)>) -> Result<(), String> {
        let [w, h] = info.screen_size_px;
        if w == 0 || h == 0 {
            return Ok(());
        }
        let ppp = info.pixels_per_point;
        gl.bind_vertex_array(Some(self.vao));
        gl.active_texture(glow::TEXTURE0);
        match op {
            Op::Keep { rect, behind, key, divisor } => self.keep(gl, (window, *behind), *rect, *key, *divisor, info),
            Op::Scene { rect, rounding, scene, brightness, colors, dir, drifts, .. } => {
                gl.viewport(0, 0, w as i32, h as i32);
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                let p = &self.scene;
                gl.use_program(Some(p.program));
                quad(gl, p, *rect * ppp, [w, h]);
                gl.uniform_1_f32(p.at("u_time"), if *drifts { lights().time } else { 0.0 });
                gl.uniform_1_f32(p.at("u_radius"), rounding * ppp);
                let colors: Vec<f32> = colors.iter().flat_map(|c| c.to_normalized_gamma_f32()).collect();
                gl.uniform_4_f32_slice(p.at("u_colors"), &colors);
                gl.uniform_4_f32(p.at("u_scene"), f32::from(*scene), *brightness, dir.x, dir.y);
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                Ok(())
            }
            Op::Fall(f) => {
                gl.viewport(0, 0, w as i32, h as i32);
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                let p = &self.fall;
                gl.use_program(Some(p.program));
                quad(gl, p, f.area * ppp, [w, h]);
                let clip = f.clip * ppp;
                gl.uniform_4_f32(p.at("u_clip"), clip.left(), clip.top(), clip.right(), clip.bottom());
                gl.uniform_1_f32(p.at("u_radius"), f.rounding * ppp);
                gl.uniform_1_f32(p.at("u_time"), lights().time);
                gl.uniform_4_f32(p.at("u_way"), f.size * ppp, f.speed, f.wind, f.spin);
                let mut thrown = 0;
                {
                    let l = lights();
                    let strength = if l.window == window { l.strength } else { 0.0 };
                    let (at, age) = l.burst.filter(|b| b.0 == window && f.burst && f.flight == Flight::Fall).map_or((Pos2::ZERO, BURST), |b| (b.1, b.2));
                    if age < BURST {
                        thrown = 14;
                    }
                    gl.uniform_4_f32(p.at("u_burst"), at.x * ppp, at.y * ppp, age / BURST, f32::from(u8::from(f.rise)));
                    gl.uniform_3_f32(p.at("u_pointer"), l.pointer.x * ppp, l.pointer.y * ppp, strength * f.push);
                    gl.uniform_3_f32(p.at("u_more"), ppp, f.gusts, f.depth);
                    gl.uniform_3_f32(p.at("u_alive"), l.drift.x, l.drift.y, if f.flight == Flight::Fall { l.level } else { 0.0 });
                }
                let mut kinds: Vec<i32> = (0..64).filter(|i| f.kinds >> i & 1 == 1).collect();
                // (As many of each picture as of each shape.)
                let more = f.own.map_or(0, |o| o.3 as usize).saturating_sub(1).min(KINDS - kinds.len().min(KINDS));
                kinds.extend(std::iter::repeat_n(super::model::Piece::Own as i32, more));
                if kinds.is_empty() {
                    return Ok(());
                }
                gl.uniform_1_i32_slice(p.at("u_kinds"), &kinds);
                if let (Some((texture, light)), Some((_, all, first, n))) = (own, f.own) {
                    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                    gl.uniform_1_i32(p.at("u_own"), 0);
                    gl.uniform_4_f32(p.at("u_owns"), n as f32, f32::from(u8::from(light)), first as f32, all as f32);
                }
                gl.uniform_3_i32(p.at("u_count"), f.count as i32, kinds.len() as i32, f.flight.code() as i32);
                gl.uniform_2_f32(p.at("u_show"), f32::from(f.style), f32::from(u8::from(f.trail)));
                gl.uniform_1_f32(p.at("u_alpha"), f.opacity);
                let [r, g, b, _] = f.color.unwrap_or_default().to_normalized_gamma_f32();
                gl.uniform_4_f32(p.at("u_color"), r, g, b, f32::from(u8::from(f.color.is_some())));
                gl.draw_arrays(glow::TRIANGLES, 0, if f.flight == Flight::Sample { 6 } else { (f.count as i32 + thrown) * 6 });
                Ok(())
            }
            Op::Voice { av, reach, effect, color, strength, speed } => {
                gl.viewport(0, 0, w as i32, h as i32);
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                let p = &self.voice;
                gl.use_program(Some(p.program));
                quad(gl, p, av.expand(*reach) * ppp, [w, h]);
                gl.uniform_1_f32(p.at("u_time"), lights().time * speed);
                gl.uniform_4_f32(p.at("u_way"), av.width() / 2.0 * ppp, reach * ppp, f32::from(*effect), *strength);
                let [r, g, b, _] = color.to_normalized_gamma_f32();
                gl.uniform_4_f32(p.at("u_color"), r, g, b, 1.0);
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                Ok(())
            }
            Op::Pane(pane, behind) => {
                let copy = self.copies.get_mut(&(window, *behind));
                if copy.is_none() && !pane.film {
                    return Ok(());
                }
                gl.viewport(0, 0, w as i32, h as i32);
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                let p = &self.glass;
                gl.use_program(Some(p.program));
                quad(gl, p, pane.reach() * ppp, [w, h]);
                if let Some(copy) = copy {
                    copy.used = Instant::now();
                    gl.bind_texture(glow::TEXTURE_2D, Some(copy.texture));
                    gl.uniform_1_f32(p.at("u_scale"), 1.0 / copy.divisor as f32);
                    gl.uniform_1_f32(p.at("u_levels"), copy.levels.len() as f32);
                }
                gl.uniform_1_i32(p.at("u_back"), 0);
                gl.uniform_1_f32(p.at("u_ppp"), ppp);
                {
                    let l = lights();
                    gl.uniform_1_f32(p.at("u_time"), l.time);
                    gl.uniform_1_f32(p.at("u_level"), l.level);
                    let strength = if l.window == window { l.strength } else { 0.0 };
                    gl.uniform_3_f32(p.at("u_pointer"), l.pointer.x * ppp, l.pointer.y * ppp, strength);
                }
                gl.uniform_4_f32_slice(p.at("u"), &pane.uniforms());
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                Ok(())
            }
        }
    }

    unsafe fn keep(&mut self, gl: &glow::Context, id: (u64, Behind), rect: Rect, key: u64, divisor: u32, info: &egui::PaintCallbackInfo) -> Result<(), String> {
        let window = info.screen_size_px;
        // Copies nothing has looked through for a while go (a closed window's).
        let stale = |c: &Snapshot| c.used.elapsed().as_secs() >= 20;
        if self.copies.values().any(stale) {
            self.copies.retain(|_, c| !stale(c) || { c.delete(gl); false });
        }
        if self.copies.get(&id).is_some_and(|c| c.window != window || c.divisor != divisor) {
            if let Some(c) = self.copies.remove(&id) {
                c.delete(gl);
            }
        }
        let copy = match self.copies.entry(id) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => e.insert(Snapshot::new(gl, window, divisor)?),
        };
        copy.used = Instant::now();
        let time = lights().time.to_bits();
        if id.1 == Behind::Background {
            if copy.kept.contains(&(rect, key, time)) {
                return Ok(());
            }
            // (What was kept over this is gone.)
            copy.kept.retain(|k| !k.0.intersects(rect));
            copy.kept.push((rect, key, time));
        }

        // In whole pixels of the first level, y up.
        let d = divisor as f32;
        let (w, h) = (window[0] as f32, window[1] as f32);
        let r = rect * info.pixels_per_point;
        let x0 = (r.left().max(0.0) / d).floor() as i32;
        let x1 = ((r.right().min(w) / d).ceil() as i32).min(copy.size[0]);
        let y0 = ((h - r.bottom().min(h)) / d).floor() as i32;
        let y1 = (((h - r.top().max(0.0)) / d).ceil() as i32).min(copy.size[1]);
        if x1 <= x0 || y1 <= y0 {
            return Ok(());
        }
        gl.disable(glow::SCISSOR_TEST);
        gl.disable(glow::BLEND);
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(copy.levels[0]));
        let k = divisor as i32;
        gl.blit_framebuffer(x0 * k, y0 * k, x1 * k, y1 * k, x0, y0, x1, y1, glow::COLOR_BUFFER_BIT, if k == 1 { glow::NEAREST } else { glow::LINEAR });

        gl.use_program(Some(self.shrink.program));
        gl.uniform_1_i32(self.shrink.at("u_back"), 0);
        gl.bind_texture(glow::TEXTURE_2D, Some(copy.texture));
        gl.enable(glow::SCISSOR_TEST);
        for (i, level) in copy.levels.iter().enumerate().skip(1) {
            let of = |i: usize| copy.size.map(|s| (s >> i).max(1));
            let ([w, h], [from_w, from_h]) = (of(i), of(i - 1));
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(*level));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_BASE_LEVEL, i as i32 - 1);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, i as i32 - 1);
            gl.viewport(0, 0, w, h);
            let (sx, sy) = ((x0 >> i) - 1, (y0 >> i) - 1);
            gl.scissor(sx, sy, (x1 >> i) + 2 - sx, (y1 >> i) + 2 - sy);
            gl.uniform_4_f32(self.shrink.at("u_quad"), 0.0, 0.0, w as f32, h as f32);
            gl.uniform_2_f32(self.shrink.at("u_size"), w as f32, h as f32);
            gl.uniform_2_f32(self.shrink.at("u_texel"), 1.0 / from_w as f32, 1.0 / from_h as f32);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_BASE_LEVEL, 0);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, copy.levels.len() as i32 - 1);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        Ok(())
    }
}

impl Snapshot {
    /// Enough for the widest blur there is.
    const LEVELS: usize = 7;

    unsafe fn new(gl: &glow::Context, window: [u32; 2], divisor: u32) -> Result<Self, String> {
        let size = window.map(|s| s.div_ceil(divisor) as i32);
        // (An error from before isn't this one's.)
        while gl.get_error() != glow::NO_ERROR {}
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        let count = (1..=Self::LEVELS).take_while(|i| *i == 1 || size[0].min(size[1]) >> (i - 1) >= 4).count();
        for i in 0..count {
            gl.tex_image_2d(glow::TEXTURE_2D, i as i32, glow::RGBA8 as i32, (size[0] >> i).max(1), (size[1] >> i).max(1), 0, glow::RGBA, glow::UNSIGNED_BYTE, None);
        }
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32),
            (glow::TEXTURE_MAX_LEVEL, count as i32 - 1),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value);
        }
        let mut copy = Self { texture, levels: Vec::new(), size, window, divisor, kept: Vec::new(), used: Instant::now() };
        for i in 0..count {
            let fbo = gl.create_framebuffer()?;
            copy.levels.push(fbo);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), i as i32);
        }
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        let error = gl.get_error();
        if status != glow::FRAMEBUFFER_COMPLETE || error != glow::NO_ERROR {
            copy.delete(gl);
            return Err(format!("no copy of a {}×{} window (status {status:#x}, error {error:#x})", window[0], window[1]));
        }
        Ok(copy)
    }

    unsafe fn delete(&self, gl: &glow::Context) {
        for fbo in &self.levels {
            gl.delete_framebuffer(*fbo);
        }
        gl.delete_texture(self.texture);
    }
}

/// The quad over `rect` (pixels) of a target `size` big.
unsafe fn quad(gl: &glow::Context, p: &Program, rect: Rect, [w, h]: [u32; 2]) {
    gl.uniform_4_f32(p.at("u_quad"), rect.left(), rect.top(), rect.right(), rect.bottom());
    gl.uniform_2_f32(p.at("u_size"), w as f32, h as f32);
}
