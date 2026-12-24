// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-909, a 909-style rhythm composer. Copyright (C) 2026 cp1975-byte and contributors.

//! The eleven drum voices. Bass drum, snare, toms, rim shot and clap are modelled like the
//! analog circuits of the original machine; hi-hats and cymbals imitate its 6-bit sampled
//! metal sounds (metallic oscillators + noise, filtered and reduced to 6 bits).

use std::f32::consts::TAU;

#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

#[derive(Clone, Copy)]
pub enum FType {
    Low,
    High,
    Band,
}

impl Biquad {
    pub fn new(t: FType, f: f32, q: f32, sr: f32) -> Self {
        let mut b = Biquad::default();
        b.set(t, f, q, sr);
        b
    }
    pub fn set(&mut self, t: FType, f: f32, q: f32, sr: f32) {
        let f = f.clamp(10.0, sr * 0.45);
        let w = TAU * f / sr;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = match t {
            FType::Low => ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0),
            FType::High => ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0),
            FType::Band => (alpha, 0.0, -alpha),
        };
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = -2.0 * c / a0;
        self.a2 = (1.0 - alpha) / a0;
    }
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Small fast noise generator.
#[derive(Clone, Copy)]
pub struct Noise(pub u32);
impl Noise {
    #[inline]
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Instrument order used everywhere.
pub const BD: usize = 0;
pub const SD: usize = 1;
pub const LT: usize = 2;
pub const MT: usize = 3;
pub const HT: usize = 4;
pub const RS: usize = 5;
pub const CP: usize = 6;
pub const CH: usize = 7;
pub const OH: usize = 8;
pub const CC: usize = 9;
pub const RC: usize = 10;

/// The sound settings one hit needs (all knob values 0..1).
#[derive(Clone, Copy, Default)]
pub struct HitParams {
    pub tune: f32,
    pub decay: f32,
    pub attack: f32,
    pub tone: f32,
    pub snappy: f32,
}

#[derive(Clone)]
pub struct Voice {
    pub inst: usize,
    sr: f32,
    active: bool,
    t: f32,
    vel: f32,
    p: HitParams,
    phase: [f32; 6],
    noise: Noise,
    f1: Biquad,
    f2: Biquad,
    f3: Biquad,
    env_a: f32,
    env_b: f32,
    hold: f32,
    lastq: f32,
    sh_phase: f32,
    sh_val: f32,
    smp: [Option<&'static [f32]>; 2],
    smp_w: f32,
    smp_pos: f64,
    smp_step: f64,
    /// the machine's one noise source, shared by the snare, clap, bass-drum attack and toms
    /// (service manual: a single noise generator feeds them all); set by the engine each sample
    pub shared_noise: f32,
    /// how far the trigger is above a normal hit (0 = normal, 1 = full TOTAL ACCENT): on the
    /// hardware the accent voltage drives the envelope circuits, not only the VCA
    acc: f32,
}

#[inline]
fn tri(ph: f32) -> f32 {
    if ph < 0.5 {
        4.0 * ph - 1.0
    } else {
        3.0 - 4.0 * ph
    }
}

/// The circuits' diode/transistor shaper: rounds the triangle toward a sine.
#[inline]
fn shape(x: f32) -> f32 {
    (x * 1.5).tanh() / 1.5f32.tanh()
}

/// Cymbal ROM clock relative to the default, from the TUNE knob (piecewise, fitted to recordings).
#[inline]
fn cym_rate(tune: f32, at0: f32, at1: f32) -> f32 {
    if tune < 0.5 {
        1.0 - (1.0 - at0) * (0.5 - tune) * 2.0
    } else {
        1.0 + (at1 - 1.0) * (tune - 0.5) * 2.0
    }
}

/// Level of the recorded hats/cymbals so the default kit matches the original plug-in.
const SMP_GAIN: [f32; 11] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.19, 0.21, 0.34, 0.12];

const METAL: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

impl Voice {
    pub fn new(inst: usize, sr: f32) -> Self {
        Voice {
            inst,
            sr,
            active: false,
            t: 0.0,
            vel: 0.0,
            p: HitParams::default(),
            phase: [0.0; 6],
            noise: Noise(0x9E37_79B9 ^ (inst as u32 * 7919 + 1)),
            f1: Biquad::default(),
            f2: Biquad::default(),
            f3: Biquad::default(),
            env_a: 0.0,
            env_b: 0.0,
            hold: 0.0,
            lastq: 0.0,
            sh_phase: 0.0,
            sh_val: 0.0,
            smp: [None, None],
            smp_w: 0.0,
            smp_pos: 0.0,
            smp_step: 1.0,
            shared_noise: 0.0,
            acc: 0.0,
        }
    }

    pub fn choke(&mut self) {
        if self.active {
            // quick fade instead of a click
            self.env_a = self.env_a.min(0.3);
            self.env_b = self.env_b.min(0.3);
            self.hold = -1.0;
        }
    }

    pub fn trigger(&mut self, vel: f32, p: HitParams) {
        let sr = self.sr;
        self.active = true;
        self.t = 0.0;
        self.vel = vel;
        // a MIDI note at velocity 100 (the calibration level) gives 0.94; full accent ≈ 1.36
        self.acc = ((vel - 0.94) / 0.42).clamp(0.0, 1.0);
        self.p = p;
        self.env_a = 1.0;
        self.env_b = 1.0;
        self.hold = 0.0;
        self.phase = [0.0, 0.13, 0.37, 0.61, 0.29, 0.83];
        if matches!(self.inst, SD | LT | MT | HT) {
            // VCO-1 and VCO-2 restart from the same point on every trigger
            self.phase[0] = 0.25;
            self.phase[1] = 0.25;
        }
        self.sh_phase = 0.0;
        self.sh_val = 0.0;
        // hats and cymbals: the recorded samples of the real machine (see samples.rs)
        self.smp = [None, None];
        self.smp_pos = 0.0;
        let set = crate::samples::get();
        let base = (crate::samples::SAMPLE_RATE / sr) as f64;
        match self.inst {
            CH | OH => {
                let v = if self.inst == CH { &set.ch } else { &set.oh };
                let x = (p.decay * 5.0).clamp(0.0, 5.0);
                let i0 = (x.floor() as usize).min(5);
                let i1 = (i0 + 1).min(5);
                if !v[i0].is_empty() && !v[i1].is_empty() {
                    self.smp = [Some(v[i0].as_slice()), Some(v[i1].as_slice())];
                    self.smp_w = x - i0 as f32;
                    self.smp_step = base;
                }
            }
            CC | RC => {
                let (v, a0, a1) = if self.inst == CC { (&set.cc, 0.75, 1.47) } else { (&set.rc, 0.78, 1.33) };
                let x = (p.tune * 5.0).clamp(0.0, 5.0);
                let i = (x.round() as usize).min(5);
                if !v[i].is_empty() {
                    // the nearest recorded TUNE position, played faster/slower for the rest
                    let corr = cym_rate(p.tune, a0, a1) / cym_rate(i as f32 / 5.0, a0, a1);
                    self.smp = [Some(v[i].as_slice()), None];
                    self.smp_w = 0.0;
                    self.smp_step = base * corr as f64;
                }
            }
            _ => {}
        }
        match self.inst {
            BD => {
                self.f1 = Biquad::new(FType::Low, 2500.0 + 6000.0 * p.attack, 0.7, sr);
            }
            SD => {
                let tone_f = 3500.0 + 7000.0 * p.tone;
                self.f1 = Biquad::new(FType::Low, tone_f, 0.6, sr);
                self.f2 = Biquad::new(FType::High, 900.0, 0.6, sr);
            }
            LT | MT | HT => {
                self.f1 = Biquad::new(FType::Low, 1600.0, 0.7, sr);
            }
            RS => {
                self.f1 = Biquad::new(FType::Band, 500.0, 2.0, sr);
                self.f2 = Biquad::new(FType::High, 180.0, 0.7, sr);
            }
            CP => {
                self.f1 = Biquad::new(FType::Band, 1500.0, 1.2, sr);
                self.f2 = Biquad::new(FType::High, 500.0, 0.7, sr);
                self.f3 = Biquad::new(FType::Band, 900.0, 1.4, sr);
            }
            CH | OH => {
                self.f1 = Biquad::new(FType::High, 7200.0, 0.8, sr);
                self.f2 = Biquad::new(FType::Band, 10500.0, 0.9, sr);
                self.f3 = Biquad::new(FType::High, 5500.0, 0.7, sr);
            }
            CC => {
                let k = cym_rate(p.tune, 0.75, 1.47);
                self.f1 = Biquad::new(FType::High, 3100.0 * k, 0.7, sr);
                self.f2 = Biquad::new(FType::Band, 6000.0 * k, 0.6, sr);
                self.f3 = Biquad::new(FType::High, 1900.0 * k, 0.7, sr);
            }
            _ => {
                let k = cym_rate(p.tune, 0.78, 1.33);
                self.f1 = Biquad::new(FType::Band, 11000.0 * k, 1.4, sr);
                self.f2 = Biquad::new(FType::High, 6500.0 * k, 0.7, sr);
                self.f3 = Biquad::new(FType::Band, 5500.0 * k, 2.0, sr);
            }
        }
    }

    /// The metal sounds come out of a 6-bit PCM ROM clocked from a ~60 kHz oscillator divided
    /// by two (service manual): hold each value for one ROM clock and quantise to 64 levels.
    #[inline]
    fn crush6(&mut self, x: f32, rate: f32) -> f32 {
        self.sh_phase += rate / self.sr;
        if self.sh_phase >= 1.0 {
            self.sh_phase -= self.sh_phase.floor();
            self.sh_val = (x.clamp(-1.0, 1.0) * 31.5).round() / 31.5;
        }
        // the D/A output filter smooths the steps a little
        self.lastq += (self.sh_val - self.lastq) * 0.55;
        self.lastq
    }

    #[inline]
    fn metal(&mut self, ratio: f32) -> f32 {
        let mut s = 0.0;
        for i in 0..6 {
            self.phase[i] += METAL[i] * ratio / self.sr;
            if self.phase[i] >= 1.0 {
                self.phase[i] -= 1.0;
            }
            s += if self.phase[i] < 0.5 { 1.0 } else { -1.0 };
        }
        s / 6.0
    }

    pub fn active(&self) -> bool {
        self.active
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let sr = self.sr;
        let dt = 1.0 / sr;
        let t = self.t;
        let p = self.p;
        let fade = if self.hold < 0.0 { (-dt / 0.004f32).exp() } else { 1.0 };
        if let Some(a) = self.smp[0] {
            let pos = self.smp_pos;
            let read = |buf: &[f32]| -> Option<f32> {
                let i = pos as usize;
                if i + 1 >= buf.len() {
                    return None;
                }
                let fr = (pos - i as f64) as f32;
                Some(buf[i] + (buf[i + 1] - buf[i]) * fr)
            };
            let va = read(a);
            let vb = self.smp[1].and_then(read);
            if va.is_none() && vb.is_none() {
                self.active = false;
                return 0.0;
            }
            let w = self.smp_w;
            let mut v = va.unwrap_or(0.0) * (1.0 - w) + vb.unwrap_or(0.0) * w;
            // like the original plug-in: the open hat gets very short at low DECAY, and the ride
            // is cut at ~0.5 s
            if self.inst == OH {
                v *= (-t / (0.01 * (8.74 * p.decay).exp())).exp();
            } else if self.inst == RC {
                let end = 0.5;
                if t >= end {
                    self.active = false;
                    return 0.0;
                }
                if t > end - 0.03 {
                    v *= (end - t) / 0.03;
                }
            }
            self.smp_pos += self.smp_step;
            self.env_a *= fade;
            if self.hold < 0.0 && self.env_a < 0.001 {
                self.active = false;
            }
            self.t += dt;
            return v * SMP_GAIN[self.inst] * self.vel * if self.hold < 0.0 { self.env_a } else { 1.0 };
        }
        // Times and pitches below are fitted to a recording of the original plug-in at its
        // default knob positions (each knob at 0.5 gives the original's default sound).
        let out = match self.inst {
            BD => {
                // pitch: fast sweep down to ~50 Hz; TUNE sets the depth of the sweep
                // recorded: TUNE mostly lengthens the downward sweep (≈12 ms at 0, 21 ms at
                // centre, 38 ms at max)
                let base = 50.0;
                // the accent voltage charges the pitch-envelope capacitor higher: a deeper sweep
                let sweep = (133.0 + 77.0 * (2.0 * p.tune).min(1.0)) * (1.0 + 0.22 * self.acc);
                let tau_p = 0.012 * (p.tune * 1.15).exp();
                let f = base + sweep * (-t / tau_p).exp() + 40.0 * (-t / 0.004).exp();
                self.phase[0] += f / sr;
                if self.phase[0] >= 1.0 {
                    self.phase[0] -= 1.0;
                }
                let s = (TAU * self.phase[0]).sin();
                // the circuit's waveshaper rounds the triangle toward a sine
                let body = (s * 1.6).tanh() / 1.6f32.tanh();
                // recorded: -20 dB at 0.185 s, -40 dB at 0.29 s
                // recorded -20/-40 dB: DECAY 0 → 0.08/0.105 s, centre → 0.185/0.29 s, max → 0.27/0.48 s
                let d = p.decay;
                let tau = 0.0457 * if d < 0.5 { 4.15f32.powf((d - 0.5) * 2.0) } else { 2f32.powf((d - 0.5) * 2.0) };
                let hold = if d < 0.5 { 0.058 + 0.07 * d } else { 0.093 - 0.012 * (d - 0.5) };
                let amp = if t < hold { 1.0 - 0.25 * t / hold } else { 0.75 * (-(t - hold) / tau).exp() };
                let click_env = (-t / 0.0025).exp();
                let n = self.shared_noise;
                let click = self.f1.run(n * 0.8 + if t < 0.0007 { 1.0 } else { 0.0 }) * click_env * p.attack.sqrt() * 1.25 * (1.0 + 0.5 * self.acc);
                if amp < 0.0003 && t > hold {
                    self.active = false;
                }
                body * amp * 0.92 + click
            }
            SD => {
                // Service manual: two triangle VCOs (VCO-1 lower) restarted together by TRIG;
                // the control-voltage generator bends the pitch for ~20 ms after the 2 ms trigger.
                // Recorded: -20 dB at 0.08 s, -40 dB at 0.21 s, drum tone first, snappy noise tail.
                let k = 0.65 + 0.7 * p.tune;
                let bend = if t < 0.002 { 1.0 } else { (-(t - 0.002) / 0.02).exp() } * (1.0 + 0.3 * self.acc);
                let f1 = 176.0 * k * (1.0 + 0.45 * bend);
                let f2 = 332.0 * k * (1.0 + 0.30 * bend);
                self.phase[0] = (self.phase[0] + f1 / sr).fract();
                self.phase[1] = (self.phase[1] + f2 / sr).fract();
                let tone_env = (-t / (0.024 + 0.01 * (1.0 - p.tone))).exp() * (1.0 + 0.4 * bend);
                let tone = (tri(self.phase[0]) * 0.85 + tri(self.phase[1]) * 0.5) * tone_env;
                let n = self.shared_noise;
                let lp = self.f1.run(n);
                let hp = self.f2.run(lp);
                let noise_env = (-t / (0.035 + 0.045 * p.tone)).exp();
                let snap = (hp * 1.5 + lp * 0.25) * p.snappy * noise_env * (1.0 + 0.2 * self.acc);
                if t > 0.05 && noise_env < 0.0003 && tone_env < 0.0003 {
                    self.active = false;
                }
                ((tone * 1.3 + snap) * 1.0).tanh()
            }
            LT | MT | HT => {
                // Same circuit family as the snare: triangle VCO restarted by TRIG, pitch bend
                // after the trigger, shaped toward a sine. Recorded settle pitches at default
                // TUNE: LT ~88 Hz, MT ~112 Hz, HT ~138 Hz.
                // recorded: settle pitch LT 58/88/112 Hz, MT 79/112/150, HT 104/138/167 (TUNE 0/centre/max)
                let (lo, hi, tau50, h50) = match self.inst {
                    LT => (60.0, 114.0, 0.0957, 0.116),
                    MT => (78.0, 148.0, 0.065, 0.055),
                    _ => (106.0, 170.0, 0.061, 0.068),
                };
                let d = p.decay;
                let tau0 = tau50 * if d < 0.5 { 0.61 + 0.78 * d } else { 1.0 + 0.44 * (d - 0.5) };
                let hold = h50 * (0.35 + 1.3 * d.min(0.5)) + if d > 0.5 { (d - 0.5) * 0.06 } else { 0.0 };
                let f0 = lo + (hi - lo) * p.tune;
                let bend = if t < 0.002 { 1.0 } else { (-(t - 0.002) / 0.022).exp() };
                let f = f0 * (1.0 + 0.4 * (1.0 + 0.35 * self.acc) * bend);
                self.phase[0] = (self.phase[0] + f / sr).fract();
                self.phase[1] = (self.phase[1] + f * 1.5 / sr).fract();
                let tau = tau0;
                let amp = if t < hold { 1.0 - 0.2 * t / hold } else { 0.8 * (-(t - hold) / tau).exp() };
                let s = shape(tri(self.phase[0])) + 0.12 * tri(self.phase[1]) * (-t / 0.03).exp();
                let n = self.f1.run(self.shared_noise) * (-t / 0.015).exp() * 0.2;
                if amp < 0.0003 && t > hold {
                    self.active = false;
                }
                (s * amp + n) * 0.85
            }
            RS => {
                // recorded: energy around 500 Hz with a 220 Hz part, gone after ~40 ms
                self.phase[0] = (self.phase[0] + 220.0 / sr).fract();
                self.phase[1] = (self.phase[1] + 500.0 / sr).fract();
                self.phase[2] = (self.phase[2] + 1700.0 / sr).fract();
                let s = (TAU * self.phase[0]).sin() * 0.5 * (-t / 0.009).exp() + (TAU * self.phase[1]).sin() * 0.9 * (-t / 0.006).exp() + (TAU * self.phase[2]).sin() * 0.12 * (-t / 0.004).exp();
                let y = self.f2.run(s);
                if t > 0.1 {
                    self.active = false;
                }
                (y * 2.2).tanh() * 0.85
            }
            CP => {
                // a few quick bursts, then a short reverb-like tail (recorded: -20 dB 0.08 s, -40 dB 0.32 s)
                let burst = 0.0105;
                let (env, tail) = if t < burst * 3.0 {
                    let ph = t % burst;
                    ((-ph / 0.0032).exp(), 0.0)
                } else {
                    let tt = t - burst * 3.0;
                    ((-tt / 0.006).exp() * 0.9, (-tt / 0.08).exp() * 0.08)
                };
                let n = self.shared_noise;
                let y = self.f2.run(self.f1.run(n)) * env + self.f3.run(n) * tail * 1.6;
                if t > 0.8 {
                    self.active = false;
                }
                (y * 3.6).tanh() * 0.95
            }
            CH | OH => {
                // 6-bit PCM; the original's hats sit far below the drums (about -18 dB)
                let m = self.metal(1.0) * 0.55 + self.noise.next() * 0.45;
                let y = self.f3.run(self.f1.run(m) + self.f2.run(m) * 0.6);
                // recorded: the decay knob sets the envelope, the end of the ROM cuts CH at ~0.14 s and OH at ~0.47 s
                let d = p.decay;
                let (tau, end) = if self.inst == CH {
                    (if d < 0.5 { 0.0087 * (d * 2.8).exp() } else { 0.035 + 0.008 * (d - 0.5) }, 0.14)
                } else {
                    (if d < 0.5 { 0.01 * (d * 4.37).exp() } else { 0.089 + 0.03 * (d - 0.5) }, 0.47)
                };
                let cut = if t > end { (1.0 - (t - end) / 0.01).max(0.0) } else { 1.0 };
                let amp = (-t / tau).exp() * cut * if t < 0.0015 { t / 0.0015 } else { 1.0 };
                if t > 0.005 && (amp < 0.0003 || cut <= 0.0) {
                    self.active = false;
                }
                self.crush6(y * 2.2 * amp, 30_000.0) * 0.26
            }
            CC => {
                // the sample ends at the end of the ROM: recorded 1.16 / 0.875 / 0.6 s at TUNE 0 / centre / max
                let ratio = cym_rate(p.tune, 0.75, 1.47);
                let m = self.metal(ratio * 1.38) * 0.5 + self.noise.next() * 0.6;
                let y = self.f3.run(self.f1.run(m) * 0.8 + self.f2.run(m) * 0.7);
                let end = 0.88 / ratio;
                let cut = if t > end - 0.12 { ((end - t) / 0.12).max(0.0) } else { 1.0 };
                let amp = ((-t / 0.03).exp() * 0.4 + (-t / 0.5).exp() * 0.75) * cut;
                if t > 0.01 && (amp < 0.0003 || t >= end) {
                    self.active = false;
                }
                self.crush6(y * 1.9 * amp, 30_000.0 * ratio) * 0.3
            }
            _ => {
                // ride: the sample is cut at ~0.5 s at default TUNE
                // recorded: ride TUNE changes the pitch (×0.78 … ×1.33) but the sample length stays ~0.5 s
                let ratio = cym_rate(p.tune, 0.78, 1.33);
                let m = self.metal(ratio * 2.05) * 0.8 + self.noise.next() * 0.25;
                let y = self.f2.run(self.f1.run(m) * 1.2 + self.f3.run(m) * 0.5);
                let end = 0.5;
                let cut = if t > end - 0.02 { ((end - t) / 0.02).max(0.0) } else { 1.0 };
                let amp = ((-t / 0.02).exp() * 0.3 + (-t / (0.7 / (ratio * ratio))).exp() * 0.7) * cut;
                if t > 0.01 && (amp < 0.0003 || t >= end) {
                    self.active = false;
                }
                self.crush6(y * 1.7 * amp, 30_000.0 * ratio) * 0.42
            }
        };
        self.env_a *= fade;
        if self.hold < 0.0 && self.env_a < 0.001 {
            self.active = false;
        }
        self.t += dt;
        let y = out * self.vel * if self.hold < 0.0 { self.env_a } else { 1.0 };
        // the transistor VCAs start to saturate when an accent drives them hard
        if self.acc > 0.0 {
            let k = 0.5 * self.acc;
            y * (1.0 - k) + y.tanh() * k
        } else {
            y
        }
    }
}
