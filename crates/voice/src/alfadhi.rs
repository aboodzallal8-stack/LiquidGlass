//! Rencord's ALFADHI: a strong echo and a voice amplifier for your microphone. It runs
//! after noise suppression, automatic gain and the send gate, so none of them can take the
//! echo out or turn the voice back down, and before soundboard sounds are added.

use crate::Frame;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

pub const MAX_DELAY_MS: u16 = 1000;
pub const MAX_REPEATS: u8 = 10;
pub const MAX_PERCENT: u16 = 1000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alfadhi {
    /// How loud the first repeat is, in percent of the voice; 0 is no echo.
    pub strength: u8,
    pub delay_ms: u16,
    pub repeats: u8,
    /// The voice's volume; 100 leaves it as it is.
    pub percent: u16,
    /// How much darker each repeat is than the one before, in percent: walls and
    /// distance swallow the highs first.
    pub warmth: u8,
    /// How much the voice's words are brought out, in percent.
    pub clarity: u8,
    /// How much of a room there is around the repeats, in percent.
    pub space: u8,
}

/// 0 while the plugin is off. Otherwise the settings, and a count of how often the echo was
/// switched off, so one switched off and on again between two frames still starts empty.
static CURRENT: AtomicU64 = AtomicU64::new(0);

/// `None`: the plugin is off.
pub fn set_alfadhi(settings: Option<Alfadhi>) {
    CURRENT.store(key(CURRENT.load(Ordering::Relaxed), settings), Ordering::Relaxed);
}

pub(crate) fn current() -> u64 {
    CURRENT.load(Ordering::Relaxed)
}

/// The settings in one number, each in its own bits (from the lowest: strength
/// 7, repeats 4, delay 10, percent 10, warmth 7, clarity 7, space 7), and above
/// them the count of switched off echoes, 12.
fn key(previous: u64, settings: Option<Alfadhi>) -> u64 {
    let echo = settings.is_some_and(|s| s.strength != 0);
    let offs = ((previous >> 52) as u16).wrapping_add(u16::from(previous & 127 != 0 && !echo));
    let bits = settings.map_or(0, |s| {
        let percent = |v: u8| u64::from(v.min(100));
        percent(s.strength)
            | u64::from(s.repeats.clamp(1, MAX_REPEATS)) << 7
            | u64::from(s.delay_ms.clamp(1, MAX_DELAY_MS)) << 11
            | u64::from(s.percent.clamp(100, MAX_PERCENT)) << 21
            | percent(s.warmth) << 31
            | percent(s.clarity) << 38
            | percent(s.space) << 45
    });
    bits | u64::from(offs) << 52
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Settings {
    strength: f32,
    delay: usize,
    repeats: usize,
    gain: f32,
    warmth: f32,
    clarity: f32,
    space: f32,
}

impl Settings {
    /// `None`: the plugin is off.
    fn read(key: u64) -> (Option<Self>, u16) {
        let part = |from: u32, bits: u32| (key >> from) as usize & ((1 << bits) - 1);
        let settings = (part(21, 10) != 0).then(|| Self {
            strength: part(0, 7) as f32 / 100.0,
            repeats: part(7, 4),
            delay: part(11, 10) * 48,
            gain: part(21, 10) as f32 / 100.0,
            warmth: part(31, 7) as f32 / 100.0,
            clarity: part(38, 7) as f32 / 100.0,
            space: part(45, 7) as f32 / 100.0,
        });
        (settings, (key >> 52) as u16)
    }

    /// How long the echo is still heard after the voice, in samples.
    fn tail(&self) -> usize {
        if self.strength > 0.0 { self.delay * self.repeats + if self.space > 0.0 { self.rings() as usize } else { 0 } + LOOKAHEAD } else { 0 }
    }

    /// How long the room takes to fall silent (by 60 dB), in samples: longer
    /// with a longer echo, as a cave's is.
    fn rings(&self) -> f32 {
        (0.35 + self.delay as f32 * self.repeats as f32 / 48_000.0 * 0.9).min(3.0) * 48_000.0
    }

    /// How loud the `n`th repeat is (from 1). The last is a quarter of the first.
    fn level(&self, n: usize) -> f32 {
        let fall = if self.repeats > 1 { 0.25f32.powf((n - 1) as f32 / (self.repeats - 1) as f32) } else { 1.0 };
        self.strength * 0.75 * fall
    }
}

#[derive(Default)]
pub(crate) struct Processor {
    chain: Option<Chain>,
}

impl Processor {
    /// Take what the gate lets through (`frame` if `open`, after the word start in the last
    /// `lead` frames of `kept`) and leave there what to send instead. True: `frame` goes out.
    pub fn apply(&mut self, key: u64, kept: &mut [Frame], lead: &mut usize, frame: &mut Frame, open: bool) -> bool {
        let (Some(settings), offs) = Settings::read(key) else {
            self.chain = None;
            return open;
        };
        let chain = self.chain.get_or_insert_with(|| Chain::new(settings, offs));
        if chain.offs != offs {
            chain.offs = offs;
            // Off and on again while nothing ran: what was said before is gone.
            if settings.strength > 0.0 {
                chain.clear();
            }
        }
        if open {
            chain.waiting.extend(&kept[kept.len() - *lead..]);
            chain.waiting.push_back(*frame);
        }
        *lead = 0;
        if settings.strength > 0.0 {
            // An echo rings on between words, so exactly one frame goes out per frame that
            // comes in: sending a word's start on top would pile up delay with every word.
            *frame = match chain.waiting.pop_front() {
                Some(voice) => voice,
                None if chain.ringing > 0 => [0.0; 960],
                None => {
                    chain.now = settings;
                    return false;
                }
            };
            chain.process(frame, settings);
            return true;
        }
        // No echo: everything at once, as without the plugin. (An echo just switched off
        // fades over this frame.)
        let Some(last) = chain.waiting.pop_back().or((chain.ringing > 0).then_some([0.0; 960])) else {
            chain.now = settings;
            return false;
        };
        *frame = last;
        *lead = chain.waiting.len().min(kept.len());
        let first = kept.len() - *lead;
        for slot in &mut kept[first..] {
            *slot = chain.waiting.pop_front().unwrap_or([0.0; 960]);
            chain.process(slot, settings);
        }
        chain.process(frame, settings);
        chain.clear();
        true
    }
}

/// Room for [`MAX_REPEATS`] of [`MAX_DELAY_MS`], a power of two.
const ROOM: usize = 1 << 19;

struct Chain {
    now: Settings,
    offs: u16,
    waiting: VecDeque<Frame>,
    /// What was said, for the repeats; no memory while the echo is off.
    said: Vec<f32>,
    /// The same without its highs.
    dull: Vec<f32>,
    at: usize,
    rumble: [f32; 2],
    low: [f32; 2],
    room: Room,
    /// The echo makes way for the voice.
    talks: Talks,
    /// How loud the voice was at its loudest of late.
    loud: f32,
    /// The voice's lows and mids, for `clarity`.
    bands: [f32; 3],
    lift: Lift,
    /// Samples until the last of the echo has gone out.
    ringing: usize,
    limiter: Limiter,
}

/// Tells somebody who speaks from the noise their microphone always has, which
/// is a different one for everybody: the quietest of the last seconds.
struct Talks {
    level: f32,
    noise: f32,
}

impl Default for Talks {
    fn default() -> Self {
        Self { level: 0.0, noise: 0.003 }
    }
}

impl Talks {
    /// 0 for noise, 1 for a voice, and between them no step to hear.
    fn next(&mut self, x: f32) -> f32 {
        // 1 ms up, 80 ms down.
        follow(&mut self.level, x.abs(), 0.02, 0.000_26);
        // (Twice as much after six seconds without a pause.)
        self.noise = (self.noise * 1.000_002_4).min(self.level.max(self.noise * 0.999_9)).clamp(0.000_6, 0.02);
        let x = ((self.level / self.noise).max(1e-6).log2() - 1.0).clamp(0.0, 2.0) / 2.0;
        x * x * (3.0 - 2.0 * x)
    }
}

/// Follows how loud something is: up at once, down over `slow`.
fn follow(level: &mut f32, now: f32, fast: f32, slow: f32) {
    *level += (now - *level) * if now > *level { fast } else { slow };
}

impl Chain {
    fn new(now: Settings, offs: u16) -> Self {
        Self { now, offs, waiting: VecDeque::new(), said: Vec::new(), dull: Vec::new(), at: 0, rumble: [0.0; 2], low: [0.0; 2], room: Room::default(), talks: Talks::default(), loud: 0.0, bands: [0.0; 3], lift: Lift::default(), ringing: 0, limiter: Limiter::default() }
    }

    fn clear(&mut self) {
        self.waiting.clear();
        self.said = Vec::new();
        self.dull = Vec::new();
        self.room = Room::default();
        self.low = [0.0; 2];
        self.rumble = [0.0; 2];
        self.talks = Talks::default();
        self.loud = 0.0;
        self.ringing = 0;
    }

    fn process(&mut self, frame: &mut Frame, to: Settings) {
        let from = std::mem::replace(&mut self.now, to);
        if from != to && self.ringing > 0 {
            self.ringing = to.tail();
        }
        if to.strength > 0.0 && self.said.is_empty() {
            self.said = vec![0.0; ROOM];
            self.dull = vec![0.0; ROOM];
        }
        if frame.iter().any(|x| x.abs() > 1e-4) {
            self.ringing = to.tail();
        } else {
            self.ringing = self.ringing.saturating_sub(frame.len());
        }
        let room = self.room.decay(&to);
        for (i, sample) in frame.iter_mut().enumerate() {
            let turn = (i + 1) as f32 / 960.0;
            let heard = if sample.is_finite() { sample.clamp(-1.0, 1.0) } else { 0.0 };
            let mut y = self.clearer(heard, from.clarity + (to.clarity - from.clarity) * turn);
            if !self.said.is_empty() {
                let talks = self.talks.next(heard);
                // (Down over two seconds.)
                follow(&mut self.loud, self.talks.level, 1.0, 0.000_01);
                let over = ((self.talks.level / self.loud.max(1e-4) - 0.1) / 0.3).clamp(0.0, 1.0);
                // New settings fade in over 20 ms, so changing them while you talk doesn't click.
                let mut echo = self.repeats(&to);
                if from != to {
                    let old = self.repeats(&from);
                    echo = old + (echo - old) * turn;
                }
                let space = from.space + (to.space - from.space) * turn;
                let strength = from.strength + (to.strength - from.strength) * turn;
                let around = self.room.next(echo + (self.low[0] * 0.6) * strength, room);
                echo = echo * (1.0 - 0.5 * space) + around * space;
                // The words stay in front: the echo steps back while you talk, and
                // is there in full as soon as you pause.
                y += echo * (1.0 - 0.55 * talks * over);
                // Below 180 Hz the repeats only add up to a boom over the words,
                // and the room's noise isn't worth repeating.
                self.rumble[0] += 0.0233 * (heard - self.rumble[0]);
                let kept = heard - self.rumble[0];
                self.rumble[1] += 0.0233 * (kept - self.rumble[1]);
                let kept = (kept - self.rumble[1]) * talks;
                self.said[self.at] = kept;
                // Two gentle steps down from 1.8 kHz.
                self.low[0] += 0.21 * (kept - self.low[0]);
                self.low[1] += 0.21 * (self.low[0] - self.low[1]);
                self.dull[self.at] = self.low[1];
                self.at = (self.at + 1) % ROOM;
            }
            *sample = self.limiter.next(self.lift.next(y, from.gain + (to.gain - from.gain) * turn));
        }
    }

    /// Each repeat quieter than the last, and exactly as many as asked for: with no feedback
    /// it can't build up or ring for ever.
    fn repeats(&self, s: &Settings) -> f32 {
        if s.strength == 0.0 || self.said.is_empty() {
            return 0.0;
        }
        (1..=s.repeats)
            .map(|n| {
                let at = (self.at + ROOM - n * s.delay) % ROOM;
                let dull = s.warmth * (0.4 + 0.6 * n as f32 / s.repeats as f32);
                (self.said[at] + (self.dull[at] - self.said[at]) * dull) * s.level(n)
            })
            .sum()
    }

    /// Less of what is under a voice (100 Hz) and more of what words are told
    /// apart by (2.5 to 7 kHz). Nothing changes at 0.
    fn clearer(&mut self, voice: f32, amount: f32) -> f32 {
        if amount <= 0.0 {
            return voice;
        }
        for (band, k) in self.bands.iter_mut().zip([0.013, 0.279, 0.6]) {
            *band += k * (voice - *band);
        }
        let [under, mids, highs] = self.bands;
        voice + amount * ((highs - mids) * 1.6 - under * 0.7)
    }
}

/// The room around the repeats (Schroeder's: combs side by side, whose sum goes
/// through all-passes), each with a length of its own so that none is heard as
/// a tone.
#[derive(Default)]
struct Room {
    combs: Vec<(Vec<f32>, usize, f32)>,
    smooth: Vec<(Vec<f32>, usize)>,
}

impl Room {
    const COMBS: [usize; 6] = [1427, 1523, 1657, 1789, 1931, 2053];
    const SMOOTH: [usize; 3] = [241, 577, 83];

    /// How much each comb keeps, so that all are silent at the same time.
    fn decay(&self, s: &Settings) -> [f32; 6] {
        let rings = s.rings();
        Self::COMBS.map(|n| 0.001f32.powf(n as f32 / rings))
    }

    fn next(&mut self, x: f32, keep: [f32; 6]) -> f32 {
        if self.combs.is_empty() {
            self.combs = Self::COMBS.map(|n| (vec![0.0; n], 0, 0.0)).into();
            self.smooth = Self::SMOOTH.map(|n| (vec![0.0; n], 0)).into();
        }
        let mut sum = 0.0;
        for ((line, at, low), keep) in self.combs.iter_mut().zip(keep) {
            let out = line[*at];
            sum += out;
            // Walls swallow the highs first.
            *low += 0.45 * (out - *low);
            line[*at] = x + *low * keep;
            *at = (*at + 1) % line.len();
        }
        let mut y = sum * 0.22;
        for (line, at) in &mut self.smooth {
            let old = line[*at];
            let into = y + old * 0.5;
            line[*at] = into;
            *at = (*at + 1) % line.len();
            y = old - into * 0.5;
        }
        y
    }
}

/// Makes a voice louder the way a radio does: what is quiet comes up by all of
/// `gain`, what is loud already by less, and the noise between words by nothing.
struct Lift {
    talks: Talks,
    gain: f32,
    rumble: f32,
}

impl Default for Lift {
    fn default() -> Self {
        Self { talks: Talks::default(), gain: 1.0, rumble: 0.0 }
    }
}

impl Lift {
    /// From here (-3 dBFS) on only an eighth of the rest is added.
    const KNEE: f32 = 0.7;

    fn next(&mut self, x: f32, gain: f32) -> f32 {
        // (Thumps and hum would take the room the voice needs.)
        self.rumble += 0.011 * (x - self.rumble);
        if gain <= 1.0 && self.gain <= 1.0005 {
            self.gain = 1.0;
            return x;
        }
        let x = x - self.rumble * ((self.gain - 1.0) * 2.0).clamp(0.0, 1.0);
        let mut to = 1.0 + (gain - 1.0) * self.talks.next(x);
        let loud = self.talks.level * to;
        if loud > Self::KNEE {
            to *= (loud / Self::KNEE).powf(1.0 / 8.0 - 1.0);
        }
        // 30 ms up, 10 ms down: faster is heard as a rough voice.
        follow(&mut self.gain, to, 0.000_7, 0.002);
        x * self.gain
    }
}

/// -1 dBFS.
const CEILING: f32 = 0.89;
/// 3 ms.
const LOOKAHEAD: usize = 144;

/// Turns loud peaks down before they arrive instead of cutting them off, so an amplified
/// voice stays clear.
struct Limiter {
    line: [f32; LOOKAHEAD + 1],
    wanted: [f32; LOOKAHEAD + 1],
    gains: [f32; LOOKAHEAD + 1],
    sum: f64,
    gain: f32,
    at: usize,
}

impl Default for Limiter {
    fn default() -> Self {
        const N: usize = LOOKAHEAD + 1;
        Self { line: [0.0; N], wanted: [1.0; N], gains: [1.0; N], sum: N as f64, gain: 1.0, at: 0 }
    }
}

impl Limiter {
    fn next(&mut self, x: f32) -> f32 {
        self.wanted[self.at] = if x.abs() > CEILING { CEILING / x.abs() } else { 1.0 };
        let lowest = self.wanted.iter().copied().fold(1.0, f32::min);
        // Back up over about 200 ms.
        self.gain = lowest.min(self.gain + (1.0 - self.gain) * 0.000_1);
        self.sum += f64::from(self.gain) - f64::from(self.gains[self.at]);
        self.gains[self.at] = self.gain;
        self.line[self.at] = x;
        self.at = (self.at + 1) % self.line.len();
        // (The oldest sample; every gain averaged here already allowed for it.)
        (self.line[self.at] * (self.sum / self.line.len() as f64) as f32).clamp(-CEILING, CEILING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFF: Alfadhi = Alfadhi { strength: 0, delay_ms: 200, repeats: 3, percent: 100, warmth: 0, clarity: 0, space: 0 };
    const ECHO: Alfadhi = Alfadhi { strength: 60, ..OFF };

    fn tone(level: f32) -> Frame {
        std::array::from_fn(|i| level * (std::f32::consts::TAU * i as f32 / 48.0).sin())
    }
    fn peak(frame: &[f32]) -> f32 {
        frame.iter().fold(0.0, |m, x| m.max(x.abs()))
    }
    /// One microphone frame; what goes out for it.
    fn step(p: &mut Processor, key: u64, voice: Option<Frame>) -> Vec<Frame> {
        let (mut kept, mut lead, mut frame) = ([[0.0; 960]; 3], 0, voice.unwrap_or([0.0; 960]));
        let sent = p.apply(key, &mut kept, &mut lead, &mut frame, voice.is_some());
        kept[3 - lead..].iter().copied().chain(sent.then_some(frame)).collect()
    }

    #[test]
    fn off_leaves_the_gate_and_the_voice_alone() {
        let mut p = Processor::default();
        assert_eq!(step(&mut p, 0, Some(tone(1.0))), [tone(1.0)]);
        assert!(step(&mut p, 0, None).is_empty() && p.chain.is_none());
        assert!(Settings::read(key(0, None)).0.is_none());
    }

    #[test]
    fn the_echo_rings_on_after_the_gate_closes_and_then_stops() {
        let (mut p, k) = (Processor::default(), key(0, Some(ECHO)));
        let mut sent = step(&mut p, k, Some(tone(0.5)));
        let mut silent_at = None;
        for n in 1..60 {
            let out = step(&mut p, k, None);
            if out.is_empty() {
                silent_at.get_or_insert(n);
            } else {
                assert!(silent_at.is_none(), "no old speech comes back");
            }
            sent.extend(out);
        }
        // Repeats at 200, 400 and 600 ms: 45 %, 22 % and 11 % of the voice.
        for (frame, level) in [(0, 0.5), (10, 0.225), (20, 0.112), (30, 0.056)] {
            assert!((peak(&sent[frame][200..]) - level).abs() < 0.04, "{frame}: {}", peak(&sent[frame][200..]));
        }
        assert!(peak(&sent[5]) < 0.001 && peak(&sent[15]) < 0.001, "clean between the repeats");
        assert!((31..=33).contains(&silent_at.unwrap()), "{silent_at:?}");
    }

    #[test]
    fn switching_the_echo_off_forgets_what_was_said() {
        // Frames passed while it was off, or not one (muted, or two clicks in 20 ms).
        for frames_while_off in [3, 1, 0] {
            let (mut p, on) = (Processor::default(), key(0, Some(ECHO)));
            for _ in 0..20 {
                step(&mut p, on, Some(tone(0.5)));
            }
            let off = key(on, Some(OFF));
            for n in 0..frames_while_off {
                let out = step(&mut p, off, None);
                assert!(n == 0 || out.is_empty(), "silent once faded");
                assert!(p.chain.as_ref().unwrap().said.is_empty(), "the buffer is gone");
            }
            let again = key(off, Some(ECHO));
            assert_ne!(on, again);
            for _ in 0..60 {
                assert!(step(&mut p, again, None).iter().all(|f| peak(f) < 0.001), "{frames_while_off}");
            }
        }
    }

    #[test]
    fn an_echo_sends_one_frame_per_frame_with_word_starts_in_order() {
        let (mut p, k) = (Processor::default(), key(0, Some(ECHO)));
        let mut count = 0;
        // Ten words, each with a 60 ms start kept by the gate, in one ringing echo.
        for word in 0..10 {
            for n in 0..8 {
                let mut kept = [tone(0.1); 3];
                let mut lead = if n == 0 { 3 } else { 0 };
                let mut frame = if n < 4 { tone(0.5) } else { [0.0; 960] };
                assert!(p.apply(k, &mut kept, &mut lead, &mut frame, n < 4), "word {word}");
                assert_eq!(lead, 0);
                count += 1;
                assert!(p.chain.as_ref().unwrap().waiting.len() <= 3, "the delay doesn't grow");
            }
        }
        assert_eq!(count, 80);
        // Switched off mid-word, the frames still waiting go out at once.
        let mut p = Processor::default();
        p.apply(k, &mut [tone(0.1); 3], &mut 3, &mut tone(0.5), true);
        assert_eq!(step(&mut p, key(k, Some(OFF)), Some(tone(0.5))).len(), 4);
    }

    /// A second of `level`, and how loud its end goes out.
    fn after(settings: Alfadhi, level: f32) -> f32 {
        let (mut p, k) = (Processor::default(), key(0, Some(settings)));
        (0..50).map(|_| peak(&step(&mut p, k, Some(tone(level)))[0])).last().unwrap()
    }

    #[test]
    fn a_voice_comes_up_and_its_noise_and_shouts_do_not() {
        for percent in [150u16, 200, 300, 500] {
            let got = after(Alfadhi { percent, ..OFF }, 0.05) / 0.05;
            assert!((got - f32::from(percent) / 100.0).abs() < 0.12, "{percent}: {got}");
        }
        let loud = Alfadhi { percent: 1000, ..OFF };
        assert!(after(loud, 0.3) > 0.7, "a voice gets as loud as there is room for");
        // The first noise a microphone gives is lifted by nothing, and what follows neither.
        assert!(after(loud, 0.002) < 0.003, "{}", after(loud, 0.002));
        // Nothing changes at 100 %.
        assert!((after(OFF, 0.3) - 0.3).abs() < 0.001);
    }

    #[test]
    fn the_echo_makes_way_for_the_voice_and_a_room_falls_silent() {
        let level = |frames: usize, settings: Alfadhi| {
            let (mut p, k) = (Processor::default(), key(0, Some(settings)));
            for _ in 0..40 {
                step(&mut p, k, Some(tone(0.3)));
            }
            let mut out = Vec::new();
            for _ in 0..frames {
                out = step(&mut p, k, None);
            }
            out.first().map_or(0.0, |f| peak(f))
        };
        let hall = Alfadhi { strength: 60, space: 80, ..OFF };
        assert!(level(12, hall) > 0.02, "the room is heard: {}", level(12, hall));
        assert!(level(100, hall) < 0.002 && level(160, hall) == 0.0, "{} {}", level(100, hall), level(160, hall));
    }

    #[test]
    fn it_never_clips() {
        let (mut p, k) = (Processor::default(), key(0, Some(Alfadhi { strength: 100, delay_ms: 50, repeats: 10, percent: 1000, warmth: 50, clarity: 100, space: 0 })));
        let mut last = [0.0; 960];
        for _ in 0..100 {
            last = step(&mut p, k, Some(tone(1.0)))[0];
            assert!(peak(&last) <= CEILING);
        }
        let flat = last.iter().filter(|x| x.abs() > CEILING - 0.001).count();
        assert!(flat < 96, "turned down, not cut off: {flat}");
        assert!(step(&mut p, k, Some([f32::NAN; 960]))[0].iter().all(|x| x.is_finite()));
    }

    #[test]
    fn settings_come_back_out_of_their_number() {
        let all = Alfadhi { strength: 100, delay_ms: 1000, repeats: 10, percent: 1000, warmth: 100, clarity: 100, space: 100 };
        let (s, offs) = Settings::read(key(0, Some(all)));
        assert!(s.unwrap() == Settings { strength: 1.0, delay: 48_000, repeats: 10, gain: 10.0, warmth: 1.0, clarity: 1.0, space: 1.0 } && offs == 0);
        let least = Alfadhi { strength: 0, delay_ms: 0, repeats: 0, percent: 0, warmth: 0, clarity: 0, space: 0 };
        let (s, offs) = Settings::read(key(key(0, Some(all)), Some(least)));
        assert!(s.unwrap() == Settings { strength: 0.0, delay: 48, repeats: 1, gain: 1.0, warmth: 0.0, clarity: 0.0, space: 0.0 } && offs == 1);
    }

    /// How strong the tone of `hz` is in what goes out `ms` after a click of it.
    fn heard(settings: Alfadhi, hz: f32, frames: usize) -> f32 {
        let (mut p, k) = (Processor::default(), key(0, Some(settings)));
        let burst: Frame = std::array::from_fn(|i| 0.3 * (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin());
        step(&mut p, k, Some(burst));
        (1..=frames).map(|_| step(&mut p, k, None)).last().and_then(|out| out.first().map(|f| peak(&f[300..]))).unwrap_or(0.0)
    }

    #[test]
    fn a_warm_echo_loses_its_highs_and_keeps_its_voice() {
        let warm = Alfadhi { warmth: 100, ..ECHO };
        // (The third repeat, 600 ms on.)
        let (high, low) = (heard(warm, 6000.0, 30) / heard(ECHO, 6000.0, 30), heard(warm, 300.0, 30) / heard(ECHO, 300.0, 30));
        assert!(high < 0.12 && low > 0.8, "{high} {low}");
    }

    #[test]
    fn clarity_lifts_words_and_lowers_rumble() {
        let level = |hz: f32, clarity: u8| {
            let (mut p, k) = (Processor::default(), key(0, Some(Alfadhi { clarity, ..OFF })));
            let mut last = 0.0;
            for n in 0..12 {
                let f: Frame = std::array::from_fn(|i| 0.1 * (std::f32::consts::TAU * hz * (n * 960 + i) as f32 / 48_000.0).sin());
                last = peak(&step(&mut p, k, Some(f))[0]);
            }
            last / 0.1
        };
        assert!((level(4000.0, 0) - 1.0).abs() < 0.02);
        assert!(level(4000.0, 100) > 1.3 && level(4000.0, 100) < 2.2, "{}", level(4000.0, 100));
        assert!(level(50.0, 100) < 0.75, "{}", level(50.0, 100));
        assert!((level(500.0, 100) - 1.0).abs() < 0.25, "{}", level(500.0, 100));
    }

    #[test]
    fn changing_settings_while_talking_does_not_click() {
        let (mut p, mut k) = (Processor::default(), 0);
        let mut last = 0.0f32;
        for n in 0..60u16 {
            k = key(k, Some(Alfadhi { strength: if n % 3 == 0 { 0 } else { 50 }, delay_ms: 60 + n, repeats: 3, percent: if n % 2 == 0 { 100 } else { 200 }, warmth: 0, clarity: 0, space: 0 }));
            for frame in step(&mut p, k, Some(tone(0.1))) {
                for x in frame {
                    assert!((x - last).abs() < 0.08, "frame {n}: {last} to {x}");
                    last = x;
                }
            }
        }
    }

    /// By hand: ALFADHI_IN (raw f32, 48 kHz) through the settings in
    /// ALFADHI_SET (as `Alfadhi`'s fields, with commas) into ALFADHI_OUT.
    #[test]
    #[ignore]
    fn render() {
        let var = |name: &str| std::env::var(name).unwrap();
        let s: Vec<u16> = var("ALFADHI_SET").split(',').map(|n| n.parse().unwrap()).collect();
        let k = key(0, Some(Alfadhi { strength: s[0] as u8, delay_ms: s[1], repeats: s[2] as u8, percent: s[3], warmth: s[4] as u8, clarity: s[5] as u8, space: s[6] as u8 }));
        let bytes = std::fs::read(var("ALFADHI_IN")).unwrap();
        let voice: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let mut p = Processor::default();
        let out: Vec<u8> = voice.chunks_exact(960).flat_map(|c| step(&mut p, k, Some(c.try_into().unwrap()))).flatten().flat_map(f32::to_le_bytes).collect();
        std::fs::write(var("ALFADHI_OUT"), out).unwrap();
    }
}
