// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! CIRCUIT voice model: the original's analogue voices (bass drum, snare, toms, rim shot, clap) built
//! from their parts and solved sample by sample, instead of playing measured curves back.
//!
//! The parts, as in the machine's block diagrams:
//! - the TRIG edge whose height is the accent voltage, so accent reaches every circuit;
//! - envelope capacitors charged through a diode by TRIG and discharged through the DECAY / TUNE
//!   resistances (exact RC solution every sample);
//! - VCAs: a transistor that starts conducting above a threshold voltage with a soft (exponential)
//!   knee, so a hit ends faster as its capacitor nears the threshold, and an accented hit, which
//!   charges the capacitor higher, rings longer (as measured on the original hardware);
//! - VCOs: a current-controlled integrator between two comparator levels (a slightly uneven
//!   triangle), the current set by the pitch-envelope capacitor; reset by TRIG;
//! - the differential-pair waveshaper that rounds the triangle toward a sine (tanh);
//! - bridged-T resonators (rim shot), solved exactly as damped two-capacitor networks;
//! - RC filters on the noise, the shared noise generator, and the saturating output stages.
//!
//! The component values (time constants, thresholds, the pots' tapers) are fitted to
//! recordings of the original hardware by tools/fit_circuit.py; the fit errors are listed there.

use crate::synth::{Biquad, FType, BD, HT, LT, MT, RS, SD};
use std::f32::consts::TAU;

/// Value of a part that a pot changes, measured at evenly spread pot positions (0..1).
fn pot(rows: &[f32], k: f32) -> f32 {
    let x = k.clamp(0.0, 1.0) * (rows.len() - 1) as f32;
    let i = (x.floor() as usize).min(rows.len() - 2);
    rows[i] + (rows[i + 1] - rows[i]) * (x - i as f32)
}

#[inline]
fn softplus(x: f32) -> f32 {
    if x > 20.0 {
        x
    } else {
        x.exp().ln_1p()
    }
}

/// A capacitor charged through a diode by the trigger and discharged through a resistance.
#[derive(Clone, Copy, Default)]
struct Cap {
    v: f32,
    /// discharge time constant R·C, seconds
    tau: f32,
    /// per-sample discharge factor, worked out once for `k_tau`
    k: f32,
    k_tau: f32,
}

/// the diode's charging time constant (50 µs) as a per-sample factor
#[inline]
fn charge_k(dt: f32) -> f32 {
    1.0 - (-dt / 5e-5).exp()
}

impl Cap {
    /// One sample: the diode conducts while the source is above the capacitor (charging time
    /// constant 50 µs), otherwise the capacitor discharges through its resistance.
    #[inline]
    fn step(&mut self, src: f32, dt: f32) -> f32 {
        if src > self.v {
            self.v += (src - self.v) * charge_k(dt);
        } else {
            if self.k_tau != self.tau {
                self.k_tau = self.tau;
                self.k = (-dt / self.tau.max(1e-5)).exp();
            }
            self.v *= self.k;
        }
        self.v
    }

    /// One sample with a constant-current sink instead of a resistance: drained in `drain`
    /// seconds from 1 V (a normal hit), so an accented hit lasts longer.
    #[inline]
    fn step_sink(&mut self, src: f32, dt: f32, drain: f32) -> f32 {
        if src > self.v {
            self.v += (src - self.v) * charge_k(dt);
        } else {
            self.v = (self.v - dt / drain).max(-50.0);
        }
        self.v
    }
}

/// Transistor VCA with a threshold: gain 1 at a control voltage of 1 (a normal hit).
#[derive(Clone, Copy, Default)]
struct Vca {
    th: f32,
    knee: f32,
    norm: f32,
}

impl Vca {
    fn new(th: f32, knee: f32) -> Self {
        Vca { th, knee, norm: 1.0 / (knee * softplus((1.0 - th) / knee)) }
    }
    #[inline]
    fn gain(&self, v: f32) -> f32 {
        self.knee * softplus((v - self.th) / self.knee) * self.norm
    }
}

/// Current-controlled integrator between the comparator levels ±1: rises for `rise` of the period.
#[derive(Clone, Copy, Default)]
struct Vco {
    x: f32,
    up: bool,
    rise: f32,
}

impl Vco {
    fn reset(&mut self, rise: f32) {
        self.x = 0.0;
        self.up = true;
        self.rise = rise;
    }
    #[inline]
    fn step(&mut self, f: f32, dt: f32) -> f32 {
        let (su, sd) = (2.0 * f / self.rise, 2.0 * f / (1.0 - self.rise));
        if self.up {
            self.x += su * dt;
            if self.x > 1.0 {
                // the comparator flips: the rest of this sample is spent falling
                let over = (self.x - 1.0) / su;
                self.x = 1.0 - over * sd;
                self.up = false;
            }
        } else {
            self.x -= sd * dt;
            if self.x < -1.0 {
                let over = (-1.0 - self.x) / sd;
                self.x = -1.0 + over * su;
                self.up = true;
            }
        }
        self.x
    }
}

/// Differential-pair shaper: tanh of the triangle, scaled back to ±1.
#[inline]
fn diff_pair(x: f32, drive: f32) -> f32 {
    (x * drive).tanh() / drive.tanh()
}

/// A bridged-T resonator rung by the trigger: a damped two-capacitor network, solved exactly.
#[derive(Clone, Copy, Default)]
struct Resonator {
    re: f32,
    im: f32,
    cr: f32,
    ci: f32,
}

impl Resonator {
    fn ring(f: f32, tau: f32, amp: f32, sr: f32) -> Self {
        let d = (-1.0 / (tau * sr)).exp();
        let w = TAU * f / sr;
        // the trigger's impulse leaves the energy in the capacitors: start at the top of a sine
        Resonator { re: amp, im: 0.0, cr: d * w.cos(), ci: d * w.sin() }
    }
    #[inline]
    fn step(&mut self) -> f32 {
        let (r, i) = (self.re * self.cr - self.im * self.ci, self.re * self.ci + self.im * self.cr);
        self.re = r;
        self.im = i;
        i
    }
}

/// One RC section (high-pass): the output coupling capacitors.
#[derive(Clone, Copy, Default)]
struct RcHigh {
    s: f32,
    g: f32,
}

impl RcHigh {
    fn new(f: f32, sr: f32) -> Self {
        let g = (std::f32::consts::PI * f / sr).tan();
        RcHigh { s: 0.0, g: g / (1.0 + g) }
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let v = (x - self.s) * self.g;
        let lp = v + self.s;
        self.s = lp + v;
        x - lp
    }
}

/// Bass drum: TUNE sets the pitch capacitor's discharge (fitted to the pitch of real hits, within
/// 2-5 cents); DECAY sets the current that drains the VCA capacitor, and the VCA's knee.
const BD_F0: [f32; 5] = [48.62, 49.61, 49.64, 49.47, 49.57];
const BD_SWEEP: [f32; 5] = [251.4, 244.5, 241.2, 236.0, 231.2];
const BD_PTAU: [f32; 5] = [0.00752, 0.00961, 0.01173, 0.01446, 0.02901];
/// time the current sink takes to drain a normal hit's capacitor, seconds
const BD_DRAIN: [f32; 5] = [0.0890, 0.1362, 0.1536, 0.1710, 0.1324];
const BD_KNEE: [f32; 5] = [0.2076, 0.1477, 0.1727, 0.2315, 0.6364];

/// Snare: the trigger kicks both VCOs' control voltage up and it falls back in ~5 ms (measured from
/// the spectrum of the first 15 ms of real hits); TUNE sets the base current.
const SD_F0: [f32; 5] = [111.83, 139.86, 168.09, 196.40, 227.73];
const SD_BEND: [f32; 5] = [221.0, 199.0, 177.0, 158.0, 139.0];
const SD_PTAU: f32 = 0.005;
const SD_TTAU: [f32; 5] = [0.0326, 0.0328, 0.0325, 0.0316, 0.0330];
const SD_TTH: [f32; 5] = [0.0041, 0.0035, 0.0033, 0.0020, 0.0024];
const SD_TKNEE: f32 = 0.00173;
/// the snappy (noise) capacitor and threshold, set by TONE
const SD_NTAU: [f32; 5] = [0.0574, 0.1286, 0.1343, 0.1239, 0.1393];
const SD_NTH: [f32; 5] = [0.1985, 0.2565, 0.1935, 0.1293, 0.1332];
const SD_NKNEE: f32 = 0.01533;

/// Toms. Measured on the original hardware (spectrum of every TUNE position): two oscillators on one control
/// voltage, the second at 0.676 × the first and 4-7 dB below it, dying more slowly; the sweep is
/// proportional to the pitch (it adds to the VCO current), within 9-14 cents.
struct Tom {
    /// settled pitch for TUNE 0, 10 … 100 %
    f0: [f32; 11],
    /// sweep: fast capacitor (depth, time constant), slow capacitor (depth, time constant)
    a: f32,
    t1: f32,
    b: f32,
    t2: f32,
    /// level of the second oscillator at the start, and how much longer it lasts (s)
    sub: f32,
    sub_tau: f32,
    /// the VCA capacitor and threshold for DECAY 0, 10 … 100 %
    etau: [f32; 11],
    eth: [f32; 11],
    knee: f32,
}

/// the second tom oscillator's frequency against the first
const TOM_SUB: f32 = 0.676;

const TOMS: [Tom; 3] = [
    Tom {
        f0: [54.33, 54.66, 63.16, 69.31, 75.06, 80.46, 88.19, 94.55, 100.94, 108.06, 108.56],
        a: 0.2856,
        t1: 0.03095,
        b: 0.1541,
        t2: 0.6631,
        sub: 0.35,
        sub_tau: 0.7,
        etau: [0.0683, 0.0773, 0.0897, 0.0999, 0.1048, 0.1151, 0.1228, 0.1288, 0.1316, 0.1341, 0.1379],
        eth: [0.0096, 0.0112, 0.0089, 0.0117, 0.0092, 0.0112, 0.0111, 0.0134, 0.0083, 0.0079, 0.0092],
        knee: 0.00444,
    },
    Tom {
        f0: [73.86, 76.88, 83.62, 91.43, 97.63, 106.77, 114.47, 122.95, 129.35, 137.66, 139.06],
        a: 0.2722,
        t1: 0.02598,
        b: 0.1067,
        t2: 0.2464,
        sub: 0.44,
        sub_tau: 0.97,
        etau: [0.0476, 0.0521, 0.0585, 0.0666, 0.0696, 0.0770, 0.0786, 0.0838, 0.0886, 0.0903, 0.0923],
        eth: [0.0109, 0.0091, 0.0053, 0.0039, 0.0040, 0.0065, 0.0059, 0.0043, 0.0052, 0.0048, 0.0034],
        knee: 0.00304,
    },
    Tom {
        f0: [85.39, 87.58, 97.03, 108.11, 114.86, 125.43, 131.29, 142.35, 151.33, 162.63, 163.69],
        a: 0.2747,
        t1: 0.02609,
        b: 0.108,
        t2: 0.2621,
        sub: 0.43,
        sub_tau: 0.79,
        etau: [0.0470, 0.0521, 0.0614, 0.0697, 0.0731, 0.0786, 0.0854, 0.0878, 0.0911, 0.0949, 0.0947],
        eth: [0.0102, 0.0129, 0.0049, 0.0044, 0.0037, 0.0036, 0.0041, 0.0027, 0.0025, 0.0034, 0.0025],
        knee: 0.00272,
    },
];

/// Mixer input levels (BD SD LT MT HT RS CP), set so the voices balance as on the measured hardware.
const OUT_TRIM: [f32; 7] = [1.148, 0.933, 1.216, 1.27, 1.19, 1.0, 1.0];

/// The trigger edge that charges the capacitors (the CPU's pulse, differentiated).
const TRIG_LEN: f32 = 0.0002;

#[derive(Clone, Default)]
pub struct Circuit {
    inst: usize,
    sr: f32,
    t: f32,
    /// trigger height: 1 = a normal hit, higher with accent
    h: f32,
    tune: f32,
    attack: f32,
    snappy: f32,
    pitch: Cap,
    pitch2: Cap,
    amp: Cap,
    amp2: Cap,
    click: Cap,
    vca: Vca,
    vca2: Vca,
    vco: [Vco; 3],
    res: [Resonator; 4],
    f1: Biquad,
    f2: Biquad,
    f3: Biquad,
    out_hp: RcHigh,
    live: bool,
}

impl Circuit {
    pub fn trigger(&mut self, inst: usize, sr: f32, height: f32, p: &crate::synth::HitParams) {
        *self = Circuit { inst, sr, h: height.max(0.0), tune: p.tune, attack: p.attack, snappy: p.snappy, live: true, ..Default::default() };
        self.out_hp = RcHigh::new(12.0, sr);
        match inst {
            BD => {
                self.pitch.tau = pot(&BD_PTAU, p.tune);
                self.amp.tau = pot(&BD_DRAIN, p.decay);
                self.vca = Vca::new(0.0, pot(&BD_KNEE, p.decay));
                self.click.tau = 0.0006;
                self.vco[0].reset(0.47);
                self.f1 = Biquad::new(FType::Low, 8500.0, 0.7, sr);
            }
            SD => {
                self.pitch.tau = SD_PTAU;
                self.amp.tau = pot(&SD_TTAU, p.tune);
                self.vca = Vca::new(pot(&SD_TTH, p.tune), SD_TKNEE);
                self.amp2.tau = pot(&SD_NTAU, p.tone);
                self.vca2 = Vca::new(pot(&SD_NTH, p.tone), SD_NKNEE);
                self.vco[0].reset(0.44);
                self.vco[1].reset(0.5);
                self.f1 = Biquad::new(FType::Low, 12000.0 - 9000.0 * p.tone, 0.6, sr);
                self.f2 = Biquad::new(FType::High, 1300.0, 0.6, sr);
            }
            LT | MT | HT => {
                let tm = &TOMS[inst - LT];
                self.pitch.tau = tm.t1;
                self.pitch2.tau = tm.t2;
                self.amp.tau = pot(&tm.etau, p.decay);
                self.vca = Vca::new(pot(&tm.eth, p.decay), tm.knee);
                self.click.tau = 0.015;
                self.vco[0].reset(0.47);
                self.vco[1].reset(0.5);
                self.f1 = Biquad::new(FType::Low, 1600.0, 0.7, sr);
            }
            RS => {
                // three bridged-T networks rung by the trigger (224 / 479 / 1011 Hz), the lowest
                // with a second, slower mode
                self.res = [
                    Resonator::ring(224.0, 0.0105, 1.0, sr),
                    Resonator::ring(224.0, 0.026, 0.14, sr),
                    Resonator::ring(479.0, 0.006, 0.75, sr),
                    Resonator::ring(1011.0, 0.004, 0.5, sr),
                ];
                self.f2 = Biquad::new(FType::High, 180.0, 0.7, sr);
            }
            _ => {
                // clap: a sawtooth envelope generator retriggered by a ~98 Hz multivibrator for
                // three cycles, then the "reverb" capacitor
                self.amp.tau = 0.0019;
                self.amp2.tau = 0.075;
                self.f1 = Biquad::new(FType::Band, 950.0, 1.1, sr);
                self.f2 = Biquad::new(FType::High, 500.0, 0.7, sr);
                self.f3 = Biquad::new(FType::Band, 900.0, 1.4, sr);
            }
        }
    }

    pub fn live(&self) -> bool {
        self.live
    }

    /// One sample; `noise` is the machine's shared noise generator.
    #[inline]
    pub fn next(&mut self, noise: f32) -> f32 {
        let dt = 1.0 / self.sr;
        let t = self.t;
        self.t += dt;
        let trig = t < TRIG_LEN;
        let h = self.h;
        let y = match self.inst {
            BD => {
                // the pitch capacitor is clamped (a normal and an accented hit sweep alike)
                let vp = self.pitch.step(if trig { 1.0 } else { 0.0 }, dt);
                let f = pot(&BD_F0, self.tune) + pot(&BD_SWEEP, self.tune) * vp;
                let tri = self.vco[0].step(f, dt);
                let body = diff_pair(tri, 0.9);
                let drain = self.amp.tau;
                let va = self.amp.step_sink(if trig { h } else { f32::MIN }, dt, drain);
                let g = self.vca.gain(va);
                // ATTACK: the trigger edge and a burst of noise through their own fast VCA
                let edge = t < 0.0005;
                let vc = self.click.step(if edge { h } else { 0.0 }, dt);
                let pulse = if edge { 1.0 } else { 0.0 };
                let click = self.f1.run((noise * 0.8 + pulse) * vc) * self.attack.powf(0.8) * 1.05;
                if t > 0.1 && g < 1e-5 {
                    self.live = false;
                }
                body * g * 0.92 + click
            }
            SD => {
                // the trigger kicks the VCOs' control voltage, which falls back in ~5 ms
                let vp = self.pitch.step(if trig { 1.0 } else { 0.0 }, dt);
                let f1 = pot(&SD_F0, self.tune) + pot(&SD_BEND, self.tune) * vp;
                let f2 = f1 * (1.63 - 0.11 * self.tune);
                let a = diff_pair(self.vco[0].step(f1, dt), 1.0);
                let b = diff_pair(self.vco[1].step(f2, dt), 1.3);
                let gt = self.vca.gain(self.amp.step(if trig { h } else { 0.0 }, dt));
                let tone = (a + 0.35 * b) * gt;
                let lp = self.f1.run(noise);
                let hp = self.f2.run(lp);
                let gn = self.vca2.gain(self.amp2.step(if trig { h } else { 0.0 }, dt));
                let snap = (hp * 1.5 + lp * 0.25) * 0.36 * self.snappy * gn;
                if t > 0.05 && gt < 1e-5 && gn < 1e-5 {
                    self.live = false;
                }
                (tone * 0.55 + snap).tanh()
            }
            LT | MT | HT => {
                let tm = &TOMS[self.inst - LT];
                let src = if trig { 1.0 } else { 0.0 };
                let v1 = self.pitch.step(src, dt);
                let v2 = self.pitch2.step(src, dt);
                let f = pot(&tm.f0, self.tune) * (1.0 + tm.a * v1 + tm.b * v2);
                // while the sweep current is high the integrator charges faster than it discharges:
                // an uneven triangle, whose 2nd harmonic (-12 dB at first) fades with the sweep
                self.vco[0].rise = 0.47 - 0.25 * v1;
                let fade = (-t / tm.sub_tau).exp();
                let main = diff_pair(self.vco[0].step(f, dt), 0.5) * fade;
                let sub = diff_pair(self.vco[1].step(f * TOM_SUB, dt), 1.3) * tm.sub;
                let g = self.vca.gain(self.amp.step(if trig { h } else { 0.0 }, dt));
                // the VCA values were fitted to the envelope of the two oscillators together
                let s = (main + sub) / (fade + tm.sub);
                let n = self.f1.run(noise) * self.click.step(if trig { h } else { 0.0 }, dt) * 0.11;
                if t > 0.05 && g < 1e-5 {
                    self.live = false;
                }
                (s * g + n) * 0.85
            }
            RS => {
                let s: f32 = self.res.iter_mut().map(|r| r.step()).sum::<f32>() * h;
                if t > 0.18 {
                    self.live = false;
                }
                // the output transistor clips the ringing
                (self.f2.run(s) * 0.6).tanh() * 1.3
            }
            _ => {
                let burst = 0.0102;
                let k = (t / burst) as usize;
                // each multivibrator pulse charges the sawtooth capacitor; the fourth one is let go
                // more slowly, and the reverb capacitor takes over
                let charge = match k {
                    0 | 1 | 2 if t - k as f32 * burst < 0.0002 => [0.4, 1.0, 0.85][k] * h,
                    3 if t - 3.0 * burst < 0.0002 => 0.42 * h,
                    _ => 0.0,
                };
                if k >= 3 {
                    self.amp.tau = 0.004;
                }
                let e = self.amp.step(charge, dt);
                let rv = self.amp2.step(if k == 3 && t - 3.0 * burst < 0.0002 { 0.05 * h } else { 0.0 }, dt);
                let y = self.f2.run(self.f1.run(noise)) * e + self.f3.run(noise) * rv * 1.6;
                if t > 0.8 {
                    self.live = false;
                }
                (y * 1.6).tanh() * 2.0
            }
        };
        // output coupling capacitor, the mixer resistor and the buffer's supply rails
        let y = self.out_hp.run(y) * OUT_TRIM[self.inst];
        4.0 * (y / 4.0).tanh()
    }
}
