// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! CIRCUIT voice model: the original's analogue voices (bass drum, snare, toms, rim shot, clap)
//! simulated part by part from the voicing board's schematic (service manual, circuit diagram of
//! the voicing board), solved sample by sample.
//!
//! The parts and how each is solved:
//! - envelope capacitors (their value from the schematic) charged through a diode from the
//!   trigger / accent bus and discharged through the resistors and pots around them, and by the
//!   base current of the transistor they drive: the exact exponential solution every sample;
//! - VCAs: the saturated-transistor VCA of the original (signal on the collector through a 47 Ω
//!   divider, emitter into the mixer's virtual earth, base fed from the envelope capacitor through
//!   its resistor). Solved with the Ebers-Moll equations: the base current follows the Shockley
//!   diode law (so a hit fades out softly when the capacitor nears 0.6 V), and the emitter current
//!   bends unevenly with the collector voltage, which gives the voices their 2nd harmonic;
//! - VCOs: an op-amp integrator between the levels of a Schmitt comparator (a triangle in volts),
//!   its current set by the control voltage; the frequency ratio of the voices' second and third
//!   VCOs is the ratio of their integrator capacitors;
//! - waveshapers: the triangle through a resistor into two anti-parallel silicon diodes (the
//!   "sine" of the schematic), solved with Newton's method on the diode equation;
//! - resonators (rim shot) and noise filters (snare, clap): the bridged-T and multiple-feedback
//!   op-amp filters, their frequency and Q worked out from their resistors and capacitors;
//! - the toms' three VCOs (the third, at 1.833 ×, rings only in the first ~30 ms, on its own
//!   short envelope C25 0.056 µF);
//! - the output amplifiers, whose swing ends at their supply rails.
//!
//! Where the scan of the schematic can't be read, or a part's tolerance moves this machine away
//! from the nominal value, the value is fitted to recordings of the original hardware: the
//! pitch of the bass drum and toms and the snare's two VCOs (tools/fit_circuit.py), and the
//! envelope networks, levels and drive marked "fitted" below (tools/calibrate_circuit.py, scored
//! by tools/score_circuit.py on envelope, spectrum, pitch and accent). Found this way: the bass
//! drum's envelope is held for about 60 ms by a gate pulse before it decays (its flat top), and
//! its DECAY network then comes out at the schematic's values.

use crate::synth::{Biquad, FType, BD, HT, LT, MT, RS, SD};
use std::f32::consts::TAU;

/// Value of a part that a pot changes, measured at evenly spread pot positions (0..1).
fn pot(rows: &[f32], k: f32) -> f32 {
    let x = k.clamp(0.0, 1.0) * (rows.len() - 1) as f32;
    let i = (x.floor() as usize).min(rows.len() - 2);
    rows[i] + (rows[i + 1] - rows[i]) * (x - i as f32)
}

/// A-taper ("audio", marked A in the schematic) pot: the fraction of its resistance in circuit
/// at rotation 0, 25 … 100 %, measured on the bass drum's TUNE pot.
const POT_A: [f32; 5] = [0.025, 0.099, 0.178, 0.284, 0.977];
/// B-taper (linear) pot, with its end resistance
fn pot_b(k: f32) -> f32 {
    0.01 + 0.98 * k.clamp(0.0, 1.0)
}

/// Developer hook: `--features calibrate` lets LINUX9009_PARTS="name=value,..." replace a value
/// (used by the calibration scripts; the normal build always uses the values written here).
#[cfg(feature = "calibrate")]
fn cal(name: &str, v: f32) -> f32 {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static M: OnceLock<HashMap<String, f32>> = OnceLock::new();
    let m = M.get_or_init(|| {
        std::env::var("LINUX9009_PARTS")
            .unwrap_or_default()
            .split(',')
            .filter_map(|kv| {
                let (k, v) = kv.split_once('=')?;
                Some((k.trim().to_string(), v.trim().parse().ok()?))
            })
            .collect()
    });
    m.get(name).copied().unwrap_or(v)
}
#[cfg(not(feature = "calibrate"))]
#[inline]
fn cal(_: &str, v: f32) -> f32 {
    v
}

// ---------------------------------------------------------------- semiconductor data

/// thermal voltage at 27 °C
const VT: f32 = 0.025_852;
/// 1SS133 switching diode: saturation current and emission coefficient × VT
const D_IS: f32 = 2.52e-9;
const D_NVT: f32 = 1.752 * VT;
/// 2SC2603-class NPN: saturation current, forward and reverse current gain
const Q_IS: f32 = 1.0e-14;
const Q_BF: f32 = 200.0;
const Q_BR: f32 = 25.0;
/// Reverse gain of each voice's VCA transistors (BD SD LT MT HT RS CP). They are 2SD1469, a type made for
/// muting, whose reverse gain is far above an ordinary transistor's; fitted to the recordings.
const VCA_BR: [f32; 7] = [14.6, 14.7, 23.5, 52.9, 40.5, 12.2, 25.0];
/// emission coefficient of the base junction at a few µA (recombination makes it above 1)
const VCA_NB: [f32; 7] = [1.0, 1.194, 1.0, 1.0, 1.0, 1.0, 1.0];
/// forward drop of a conducting charge diode
const VD: f32 = 0.6;
/// on-resistance of the trigger switch transistor and its diode
const R_SW: f32 = 100.0;
/// leakage of an electrolytic / film capacitor with nothing else to discharge it
const R_LEAK: f32 = 1.0e7;

// ---------------------------------------------------------------- parts

/// An envelope capacitor: charged through a diode (forward drop `vd`) from a source with
/// resistance `rs`, discharged through `r` and by a current drawn from it (a transistor base).
#[derive(Clone, Copy, Default)]
struct Rc {
    v: f32,
    g: f32,
    gs: f32,
    vd: f32,
    k_off: f32,
    k_on: f32,
}

impl Rc {
    fn new(c: f32, r: f32, rs: f32, vd: f32, dt: f32) -> Self {
        let (g, gs) = (1.0 / r, 1.0 / rs);
        Rc { v: 0.0, g, gs, vd, k_off: (-dt * g / c).exp(), k_on: (-dt * (g + gs) / c).exp() }
    }

    /// One sample: `src` is the source voltage (f32::MIN = no source), `i_out` the current drawn.
    #[inline]
    fn step(&mut self, src: f32, i_out: f32) -> f32 {
        let s = src - self.vd;
        if s > self.v {
            let vinf = (s * self.gs - i_out) / (self.g + self.gs);
            self.v = vinf + (self.v - vinf) * self.k_on;
        } else {
            let vinf = -i_out / self.g;
            self.v = vinf + (self.v - vinf) * self.k_off;
        }
        self.v
    }
}

/// The saturated-transistor VCA: base fed from an envelope capacitor through `rb`.
#[derive(Clone, Copy, Default)]
struct Vca {
    rb: f32,
    /// reverse current gain of this transistor
    br: f32,
    /// emission coefficient × VT of its base junction at the small currents it runs at
    nvt: f32,
    vbe: f32,
    last: f32,
    ib: f32,
}

impl Vca {
    fn new(rb: f32) -> Self {
        Vca { rb, br: Q_BR, nvt: VT, ..Default::default() }
    }

    /// Solve the base current for the capacitor voltage `vc` (Shockley diode + resistor).
    #[inline]
    fn base(&mut self, vc: f32) -> f32 {
        if vc <= 0.02 {
            self.vbe = vc.max(0.0);
            self.last = vc;
            self.ib = 0.0;
            return 0.0;
        }
        let rs = self.rb * Q_IS * (1.0 / Q_BF + 1.0 / self.br);
        // start from above the root (Newton then converges from one side on the convex curve)
        let n = self.nvt;
        let mut v = if vc > self.last || self.vbe <= 0.0 { n * (1.0 + vc / rs).ln() } else { self.vbe };
        v = v.min(vc);
        for _ in 0..3 {
            let e = (v / n).exp();
            let f = v + rs * (e - 1.0) - vc;
            v -= f / (1.0 + rs * e / n);
        }
        self.vbe = v;
        self.last = vc;
        self.ib = ((vc - v) / self.rb).max(0.0);
        self.ib
    }

    /// Emitter current (into the mixer) for a collector-emitter voltage `vce` (Ebers-Moll).
    #[inline]
    fn emitter(&self, vce: f32) -> f32 {
        let y = (-vce / VT).exp();
        self.ib * (1.0 + (1.0 - y * (1.0 + 1.0 / self.br)) / (1.0 / Q_BF + y / self.br))
    }
}

/// Two anti-parallel diodes fed through a resistor (conductance `gi`), loaded by `gl`.
#[derive(Clone, Copy, Default)]
struct Clamp {
    v: f32,
    gi: f32,
    gl: f32,
}

impl Clamp {
    fn new(r_in: f32, r_load: f32) -> Self {
        Clamp { v: 0.0, gi: 1.0 / r_in, gl: 1.0 / r_load }
    }
    #[inline]
    fn run(&mut self, vin: f32) -> f32 {
        let mut v = self.v;
        for _ in 0..3 {
            let e = (v / D_NVT).exp();
            let ie = 1.0 / e;
            let f = (vin - v) * self.gi - D_IS * (e - ie) - v * self.gl;
            let fp = -self.gi - D_IS * (e + ie) / D_NVT - self.gl;
            v -= (f / fp).clamp(-0.15, 0.15);
        }
        self.v = v;
        v
    }
}

/// Integrator between the comparator levels ±1 (scaled by the comparator voltage by the caller).
#[derive(Clone, Copy, Default)]
struct Vco {
    x: f32,
    up: bool,
}

impl Vco {
    /// Where in its cycle the trigger lets it go: 0 at the bottom, 0.5 at the top.
    fn start(&mut self, phase: f32) {
        let p = phase.rem_euclid(1.0);
        self.up = p < 0.5;
        self.x = if self.up { 4.0 * p - 1.0 } else { 3.0 - 4.0 * p };
    }
    #[inline]
    fn step(&mut self, f: f32, dt: f32) -> f32 {
        let s = 4.0 * f;
        if self.up {
            self.x += s * dt;
            if self.x > 1.0 {
                self.x = 2.0 - self.x;
                self.up = false;
            }
        } else {
            self.x -= s * dt;
            if self.x < -1.0 {
                self.x = -2.0 - self.x;
                self.up = true;
            }
        }
        self.x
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

/// Bridged-T / multiple-feedback band-pass with two equal capacitors C, the feedback resistor
/// `r1` and the resistor to earth `r2`: centre frequency and Q.
fn bridged_t(c: f32, r1: f32, r2: f32) -> (f32, f32) {
    (1.0 / (std::f32::consts::TAU * c * (r1 * r2).sqrt()), 0.5 * (r1 / r2).sqrt())
}

// ---------------------------------------------------------------- the voices' values

/// The accent bus for a normal hit, volts (an accented hit is higher, up to about twice)
const V_ACC: f32 = 10.5;

/// Bass drum. Pitch: C9 0.33 µF charged by TRIG, discharged through R57 22k + TUNE (VR2 100k A)
/// and R26 330k into the CV summer; the VCO's frequency for the capacitor's voltage (the CV
/// network's gain and the pot's loading) is measured (within 2-5 cents).
const BD_F0: [f32; 5] = [48.62, 49.61, 49.64, 49.47, 49.57];
const BD_SWEEP: [f32; 5] = [251.4, 244.5, 241.2, 236.0, 231.2];


/// Toms: the settled pitch and the two sweep capacitors (C17 / R61, C16 / R60 into the CV
/// summer) measured; three VCOs on one CV, their integrator capacitors 0.022 / 0.033 / 0.012 µF.
struct Tom {
    /// settled pitch for TUNE 0, 10 … 100 %
    f0: [f32; 11],
    /// sweep: fast capacitor (depth, time constant), slow capacitor (depth, time constant)
    a: f32,
    t1: f32,
    b: f32,
    t2: f32,
    /// the two DECAY capacitors (C23 and C21 on the low tom), farads
    c: f32,
}

const TOMS: [Tom; 3] = [
    Tom {
        f0: [54.33, 54.66, 63.16, 69.31, 75.06, 80.46, 88.19, 94.55, 100.94, 108.06, 108.56],
        a: 0.2856,
        t1: 0.03095,
        b: 0.1541,
        t2: 0.6631,
        c: 0.68e-6,
    },
    Tom {
        f0: [73.86, 76.88, 83.62, 91.43, 97.63, 106.77, 114.47, 122.95, 129.35, 137.66, 139.06],
        a: 0.2722,
        t1: 0.02598,
        b: 0.1067,
        t2: 0.2464,
        c: 0.47e-6,
    },
    Tom {
        f0: [85.39, 87.58, 97.03, 108.11, 114.86, 125.43, 131.29, 142.35, 151.33, 162.63, 163.69],
        a: 0.2747,
        t1: 0.02609,
        b: 0.108,
        t2: 0.2621,
        c: 0.47e-6,
    },
];

/// Snare: VCO-1's settled pitch and how far the trigger lifts it, Hz, for TUNE 0, 25 … 100 % (fitted to the
/// recordings). VCO-2 follows the same control voltage.
fn sd_f0() -> [f32; 5] {
    [cal("sd_f0", 114.2), cal("sd_f1", 142.0), cal("sd_f2", 168.8), cal("sd_f3", 196.5), cal("sd_f4", 225.1)]
}
fn sd_bend() -> [f32; 5] {
    [cal("sd_b0", 248.0), cal("sd_b1", 236.5), cal("sd_b2", 240.2), cal("sd_b3", 231.5), cal("sd_b4", 231.7)]
}

/// Output levels after each voice's output amplifier (BD SD LT MT HT RS CP): the voices balance
/// as on the measured hardware.
const OUT_TRIM: [f32; 7] = [0.7877, 0.2633, 0.4211, 0.5166, 0.6991, 0.0677, 0.4120];

/// When the clap's four pulses come, seconds.
const CP_AT: [f32; 4] = [0.0, 0.0103, 0.0219, 0.0320];

/// The bass drum sounds from the end of the trigger pulse on, as on the recordings.
const BD_WAIT: f32 = 0.0019;

/// The trigger pulse that charges the capacitors.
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
    tone: f32,
    vn: [f32; 2],
    gain: f32,
    lv: [f32; 3],
    pitch: Rc,
    pitch2: Rc,
    env: [Rc; 4],
    vca: [Vca; 4],
    clamp: [Clamp; 3],
    vco: [Vco; 3],
    vth: f32,
    vacc: f32,
    tom_drive: f32,
    k_acc: f32,
    ib_stop: f32,
    clip: f32,
    hold: f32,
    vce: [f32; 3],
    /// levels of the rim shot's resonators; of the clap's four pulses
    mix: [f32; 4],
    k1: f32,
    f: [Biquad; 6],
    /// first-order coupling capacitors inside the voice
    cap: [RcHigh; 2],
    /// the toms' second DECAY capacitor (C21), and its leak per sample
    v21: f32,
    k21: [f32; 2],
    out_hp: RcHigh,
    live: bool,
}

impl Circuit {
    pub fn trigger(&mut self, inst: usize, sr: f32, height: f32, p: &crate::synth::HitParams) {
        *self = Circuit { inst, sr, h: height.max(0.0), tune: p.tune, attack: p.attack, snappy: p.snappy, tone: p.tone, live: true, ..Default::default() };
        let dt = 1.0 / sr;
        let vacc = cal("vacc", V_ACC);
        self.vacc = vacc;
        self.vth = cal("sd_vth", 3.785);
        self.out_hp = RcHigh::new(if inst == SD { cal("sd_hp", 6.314) } else { 12.0 }, sr);
        // the rim shot flattens in its diodes and its VCA, long before the output amplifier does
        self.clip = if inst == RS { 1000.0 } else { 1.0 };
        // the emitter current of a VCA at full swing, for a normal hit, so `gain` gives ±1
        let ib0 = |rb: f32| (vacc - VD - 0.6) / rb;
        self.ib_stop = 1e-5 * ib0(1e6);
        match inst {
            BD => {
                // pitch: C9 0.33 µF, R57 22k + VR2 100k (A), R26 330k (normalised to a 1 V charge)
                let r = 1.0 / (1.0 / (22e3 + 100e3 * pot(&POT_A, p.tune)) + 1.0 / 330e3);
                self.pitch = Rc::new(0.33e-6, r, R_SW, 0.0, dt);
                // VCA: C8 0.33 µF, R58 47k + DECAY (VR5 1M A), Q12's base through R34 470k (fitted:
                // 64k + 0.97M, the schematic's values within the parts' tolerance)
                let rd = cal("bd_r0", 7.328e4) + cal("bd_rp", 1.006e6) * pot(&POT_A, p.decay);
                self.env[0] = Rc::new(0.33e-6, rd, R_SW, VD, dt);
                self.vca[0] = Vca::new(470e3);
                // IC11c, the output amplifier (LEVEL in its feedback): how hard a normal hit drives it
                // (barely: the flat top of a hit is the gate pulse, not clipping)
                self.k1 = cal("bd_drive", 0.154);
                // C8's charge for a normal hit against the accent bus, and how long the gate pulse
                // (Q3-Q5, C7 0.033 µF) holds it: fitted, with the accent's +6 dB
                self.k_acc = cal("bd_acc", 1.109);
                self.hold = cal("bd_hold", 0.05586);
                self.vth = cal("bd_vth", 4.699);
                // waveshaper: R52 10k into D10/D11, loaded by R53 2.2k + R43 47 Ω
                self.clamp[0] = Clamp::new(10e3, 2247.0);
                self.vce[0] = 47.0 / 2247.0;
                // ATTACK: C12 0.033 µF through R41 22k (0.73 ms), noise and the trigger edge
                self.env[1] = Rc::new(0.033e-6, 22e3, R_SW, 0.0, dt);
                self.f[0] = Biquad::new(FType::Low, cal("bd_nlp", 3985.0), 0.7, sr);
                self.vco[0].start(cal("bd_ph", 0.6939));
                self.gain = cal("bd_g", 0.4146) / (2.2 * ib0(470e3));
            }
            SD => {
                self.pitch = Rc::new(1e-6, cal("sd_pt", 0.00524) / 1e-6, R_SW, 0.0, dt);
                // ENV3 and ENV2: C83 0.1 µF and C82 0.047 µF, charged by the trigger, empty through 220 k into
                // C70 4700 pF and C79 0.01 µF, and those through R290 22 k and R293 220 k into Q50's and Q51's bases
                self.env[0] = Rc::new(cal("sd_c83", 1.094e-7), R_LEAK, R_SW, VD, dt);
                self.env[1] = Rc::new(cal("sd_c82", 5.356e-8), R_LEAK, R_SW, VD, dt);
                self.k21 = [dt / cal("sd_c70", 2.093e-9), dt / cal("sd_c79", 1.233e-8)];
                self.vca[0] = Vca::new(cal("sd_rb1", 1.525e4));
                self.vca[1] = Vca::new(220e3);
                // VCO-1: R283 10k into D65/D66, R288 1.5k + R289 47 Ω; VCO-2: R305 10k, D69/D70, R304 2.2k + R303 47 Ω
                self.clamp[0] = Clamp::new(10e3, 1547.0);
                self.clamp[1] = Clamp::new(10e3, 2247.0);
                self.vce = [47.0 / 1547.0, 47.0 / 2247.0, 47.0 / 2247.0];
                // snappy, long: TONE capacitor C67 0.47 µF, R254 100k + VR7 500k (B), Q48 base R297 220k
                self.env[2] = Rc::new(0.47e-6, cal("sd_t0", 1.766e5) + cal("sd_tp", 1.0e6) * pot_b(p.tone), R_SW, VD, dt);
                self.vca[2] = Vca::new(220e3);
                // snappy, short: Q47 base R280 220k
                self.env[3] = Rc::new(cal("sd_c4", 7.129e-10), cal("sd_r4", 6.331e4), R_SW, VD, dt);
                self.vca[3] = Vca::new(220e3);
                // the noise filters: IC40a Sallen-Key low-pass (R300/R301 22k, C84 220p, C81 3300p),
                // IC39a high-pass (C75/C76 2200p, R277 47k, R276 6.8k)
                let (fl, ql) = (cal("sd_nf", 8337.0), cal("sd_nq", 1.37));
                self.f[0] = Biquad::new(FType::Low, fl, ql, sr);
                self.f[1] = Biquad::new(FType::High, 1.0 / (std::f32::consts::TAU * 2.2e-9 * (47e3f32 * 6.8e3).sqrt()), 0.5 * (47e3f32 / 6.8e3).sqrt(), sr);
                self.cap[0] = RcHigh::new(cal("sd_c80", 2260.0), sr);
                self.lv = [cal("sd_l2", 0.8075), cal("sd_na", 0.08269), cal("sd_nb", 0.0006894)];
                self.f[2] = Biquad::new(FType::Low, cal("sd_lp", 2281.0), 0.6, sr);
                self.f[3] = Biquad::new(FType::Low, cal("sd_top", 1.628e4), 0.6, sr);
                // Q44 and Q45 hold the integrators at 10 k / 47 k of the comparator's level: a quarter of the way up
                self.vco[0].start(cal("sd_ph1", 0.2084));
                self.vco[1].start(cal("sd_ph2", 0.1659));
                self.gain = cal("sd_g", 0.7) / (2.2 * ib0(220e3));
            }
            LT | MT | HT => {
                let tm = &TOMS[inst - LT];
                self.pitch = Rc::new(1e-6, tm.t1 / 1e-6, R_SW, 0.0, dt);
                self.pitch2 = Rc::new(1e-6, tm.t2 / 1e-6, R_SW, 0.0, dt);
                // DECAY (p.11): C23 empties through R100 100 k into C21, which empties through VR11 500 k (B) and
                // R111 56 k. Both are charged by the trigger; C23 feeds VCO-2's VCA Q20 through R109 220 k.
                let c = tm.c * cal("tom_c", [0.797, 0.808, 0.8505][self.inst - LT]);
                self.env[0] = Rc::new(c, R_LEAK, R_SW, VD, dt);
                self.k21 = [dt / (100e3 * c), dt / ((cal("tom_r0", [6.626e4, 4.478e4, 3.064e4][self.inst - LT]) + 500e3 * pot_b(p.decay)) * c)];
                // ENV1: C22 0.22 µF charged by TRIG through D24, let down through R108 220k into the
                // DECAY capacitor; VCO-1's VCA Q19 through R107 470k
                self.env[1] = Rc::new(0.22e-6, R_LEAK, R_SW, VD, dt);
                self.k1 = (-dt / (220e3 * 0.22e-6)).exp();
                // ENV3: C25 0.056 µF charged by TRIG through D25, drained by VCO-3's VCA Q21 (R110 470k)
                self.env[2] = Rc::new(0.056e-6, R_LEAK, R_SW, VD, dt);
                self.vca = [Vca::new(470e3), Vca::new(220e3), Vca::new(470e3), Vca::default()];
                // each VCO: R 10k into two diodes, 2.2k + 47 Ω to the VCA
                self.clamp = [Clamp::new(10e3, 2247.0); 3];
                self.vce = [47.0 / 2247.0; 3];
                self.lv = [1.0, cal("tom_l2", [0.1365, 0.2575, 0.2578][self.inst - LT]), cal("tom_l3", [0.7177, 0.8448, 0.9069][self.inst - LT])];
                self.vth = cal("tom_vth", [8.801, 9.247, 8.562][self.inst - LT]);
                self.k1 = (-dt / (220e3 * 0.22e-6)).exp();
                self.tom_drive = cal("tom_drive", [0.1845, 0.228, 0.3386][self.inst - LT]);
                // the toms' envelope capacitors are charged from their own accent buffer IC18b; how
                // high, against the VCAs' 0.6 V knee, is fitted to the recordings
                self.k_acc = cal("tom_acc", [0.6305, 0.6, 0.7059][self.inst - LT]);
                self.env[3] = Rc::new(0.033e-6, cal("tom_nt", [0.02866, 0.03557, 0.01531][self.inst - LT]) / 0.033e-6, R_SW, 0.0, dt);
                self.f[0] = Biquad::new(FType::Low, cal("tom_nlp", [4742.0, 4429.0, 5345.0][self.inst - LT]), 0.7, sr);
                for (v, p) in self.vco.iter_mut().zip([cal("tom_ph1", [0.2513, 0.3045, 0.3203][self.inst - LT]), cal("tom_ph2", [0.2392, 0.2917, 0.2933][self.inst - LT]), cal("tom_ph3", [0.2714, 0.2004, 0.2154][self.inst - LT])]) {
                    v.start(p);
                }
                self.gain = cal("tom_g", [0.5909, 0.2122, 0.1424][self.inst - LT]) / (2.2 * ib0(470e3));
            }
            RS => {
                // three bridged-T resonators (C112/C113 0.01 µF, R407 470k, R394 2.2k; C115/C116
                // 0.027 µF, R414 330k, R411 2.2k; C117/C118 4700p, R416 470k, R404 2.2k); this
                // machine's capacitors put them at 224 / 479 / 1011 Hz (measured)
                let rings = [224.3, 481.5, 1018.0];
                // this machine's Q, a little below what the parts give
                let q = [cal("rs_q1", 6.239), cal("rs_q2", 6.825), cal("rs_q3", 6.47)];
                for i in 0..3 {
                    self.f[i] = Biquad::new(FType::Band, rings[i], q[i], sr);
                }
                // LEVEL 50 k with C120 220 pF. (Later units have a 229 Hz high-pass after it, IC50b; the recorded one
                // hasn't.)
                self.f[3] = Biquad::new(FType::Low, cal("rs_lp", 1.105e4), 0.6, sr);
                self.mix = [cal("rs_a1", 1.323), cal("rs_a2", 1.105), cal("rs_a3", 2.589), 0.0];
                // the mix (R408/R415/R417 12k) into D91/D92, R423 12k + R418 680 Ω to Q65
                self.clamp[0] = Clamp::new(4e3, 12.68e3);
                self.vce[0] = cal("rs_vc", 0.02);
                // ENV: C119 0.047 µF, Q65 base through R403 1M
                self.env[0] = Rc::new(0.047e-6, cal("rs_r", 1.774e7), R_SW, VD, dt);
                self.vca[0] = Vca::new(1e6);
                self.lv = [cal("rs_drive", 0.3065), 0.0, 0.0];
                self.gain = cal("rs_g", 3.536) / (2.2 * ib0(1e6));
            }
            _ => {
                // clap: noise through the IC26b band-pass (C42/C43 4700p, R207 150k, R208 47k ∥ R209 10k)
                let (fc, q) = bridged_t(4.7e-9, 150e3, 1.0 / (1.0 / 47e3 + 1.0 / 10e3));
                self.f[0] = Biquad::new(FType::Band, fc * cal("cp_f", 0.9871), q * cal("cp_q", 1.003), sr);
                // around the BA662 VCA: C56 0.022 µF with R202 39 k, then C58 1 nF with R237 82 k (1.9 kHz)
                self.cap = [RcHigh::new(181.0, sr), RcHigh::new(cal("cp_hp", 1613.0), sr)];
                // the reverb path: R204 1 k into C57 0.47 µF
                self.f[2] = Biquad::new(FType::Low, cal("cp_lp", 2315.0), 0.5, sr);
                self.f[4] = Biquad::new(FType::Low, cal("cp_top", 1.8e4), 0.7, sr);
                // the sawtooth envelope (the multivibrator's three pulses, then let go): IC29
                self.mix = [cal("cp_a0", 5.812), cal("cp_a1", 5.741), cal("cp_a2", 4.977), cal("cp_a3", 1.677)];
                // reverb VCA Q37: C59 0.1 µF, R233 470k, base through R234 470k
                self.env[1] = Rc::new(cal("cp_c", 2.464e-7), cal("cp_r", R_LEAK), R_SW, VD, dt);
                self.vca[0] = Vca::new(470e3);
                self.lv = [cal("cp_rev", 0.0112), 0.0, 0.0];
                self.gain = 1.0 / (2.2 * ib0(470e3));
            }
        }
        for v in &mut self.vca {
            v.br = cal("qbr", VCA_BR[inst]);
            v.nvt = cal("qn", VCA_NB[inst]) * VT;
        }
    }

    pub fn live(&self) -> bool {
        self.live
    }

    /// Every VCA's base current is 100 dB below a normal hit's: the voice is silent.
    fn quiet(&self) -> bool {
        self.vca.iter().all(|v| v.ib < self.ib_stop)
    }

    /// One sample; `noise` is the machine's shared noise generator.
    #[inline]
    pub fn next(&mut self, noise: f32) -> f32 {
        let dt = 1.0 / self.sr;
        // the same noise per hertz at every sample rate
        let noise = noise * (self.sr / 48_000.0).sqrt();
        let t = self.t;
        self.t += dt;
        let trig = t < TRIG_LEN;
        let h = self.h;
        let acc = if trig { self.vacc * h } else { f32::MIN };
        let y = match self.inst {
            // The sound starts when the 2 ms trigger pulse ends; until then the output only leans down a little.
            BD if t < BD_WAIT => {
                let lean = 0.10 * (t / 0.0015).min(1.0) + 0.45 * ((t - 0.0015) / (BD_WAIT - 0.0015)).max(0.0);
                -lean * cal("bd_lean", 0.1444) * h
            }
            BD => {
                let t = t - BD_WAIT;
                let trig = t < TRIG_LEN;
                // the pitch capacitor is clamped (a normal and an accented hit sweep alike)
                let vp = self.pitch.step(if trig { 1.0 } else { f32::MIN }, 0.0);
                let f = pot(&BD_F0, self.tune) + pot(&BD_SWEEP, self.tune) * cal("bd_sw", 0.9923) * vp;
                let tri = self.vco[0].step(f, dt) * self.vth;
                let s = self.clamp[0].run(tri);
                let ib = self.vca[0].ib;
                // ENV1: C8 is held at the accent voltage while Q3-Q5's gate pulse lasts, then decays
                let held = t < self.hold;
                let vc = self.env[0].step(if held { self.vacc * h * self.k_acc } else { f32::MIN }, ib);
                self.vca[0].base(vc);
                let body = self.vca[0].emitter(s * self.vce[0]) * self.gain - self.vca[0].ib * self.gain * cal("bd_dc", -1.365);
                // ATTACK: the trigger's edge through Q8 and Q9, a resonant low-pass (R16 39 k, C4 100 pF, C3 4700 pF:
                // about 5 kHz) that makes it ring, and a short burst of noise
                let a = self.attack.powf(cal("bd_ap", 1.236)) * h;
                let ping = -(-t / cal("bd_pt", 0.0001207)).exp() * (TAU * t * cal("bd_pf", 5800.0)).cos();
                let click = ping * (cal("bd_p0", 0.0125) + cal("bd_p1", 0.03107) * a) + self.f[0].run(noise) * (-t / cal("bd_nt", 0.000669)).exp() * a * cal("bd_n", 1.771);
                if t > 0.1 && self.quiet() {
                    self.live = false;
                }
                // the op-amp's output can't swing past its supply (±13.5 V): a strong hit flattens
                -(body * self.k1).tanh() / self.k1.tanh() * 0.92 + click
            }
            SD => {
                let vp = self.pitch.step(if trig { 1.0 } else { f32::MIN }, 0.0);
                let f1 = pot(&sd_f0(), self.tune) + pot(&sd_bend(), self.tune) * vp;
                // the same CV into C69 0.01 µF and C71 0.0068 µF: 1.47 as printed, 1.56 on the recorded machine
                let f2 = f1 * cal("sd_r", 1.56);
                let a = self.clamp[0].run(self.vco[0].step(f1, dt) * self.vth);
                let b = self.clamp[1].run(self.vco[1].step(f2, dt) * self.vth);
                let mut out = 0.0;
                for i in 0..2 {
                    // Q46 and Q49 hold C70 and C79 empty until the trigger ends
                    let i220 = if trig { 0.0 } else { (self.env[i].v - self.vn[i]) / 220e3 };
                    self.env[i].step(acc, i220);
                    self.vn[i] = if trig { 0.0 } else { self.vn[i] + self.k21[i] * (i220 - self.vca[i].ib) };
                    self.vca[i].base(self.vn[i]);
                }
                // VR7 and R254 end at IC34a, a little below ground, so the noise stops rather than fades
                let i254 = if trig || self.env[2].v < 0.0 { 0.0 } else { cal("sd_neg", 0.03214) / (100e3 + 500e3 * pot_b(self.tone)) };
                // (Q42, whose base current comes through R256 1 M, gives C67 less of the accent)
                let v = self.env[2].step(if trig { self.vacc * h.powf(cal("sd_nacc", 0.6)) } else { f32::MIN }, self.vca[2].ib + i254);
                self.vca[2].base(v);
                let ib = self.vca[3].ib;
                let v = self.env[3].step(acc, ib);
                self.vca[3].base(v);
                // the transistors' emitters face the oscillators and their collectors the mixer
                let or = -1.0f32;
                out += or * self.vca[0].emitter(or * a * self.vce[0]) - self.vca[0].ib * cal("sd_dc", -3.622);
                out += (or * self.vca[1].emitter(or * b * self.vce[1]) - self.vca[1].ib * cal("sd_dc", -3.622)) * self.lv[0];
                out = self.f[2].run(out);
                // snappy: the noise VCAs' outputs summed by IC39b, gain set by SNAPPY (VR9 10k B)
                let lp = self.f[0].run(noise);
                let hp = self.f[1].run(lp);
                // Q48 (the TONE envelope) hears it through C80 0.022 µF and R299 4.7 k, Q47 (the short one) after the
                // high-pass filter
                let lo = self.cap[0].run(lp);
                let nz = self.vca[2].emitter(lo * 0.05) * self.lv[1] + self.vca[3].emitter(hp * 0.05) * self.lv[2];
                let nz = self.f[3].run(nz) * (pot_b(self.snappy) - 0.01 + cal("sd_s0", 0.00127)) * 2.0;
                out += nz;
                if t > 0.05 && self.quiet() {
                    self.live = false;
                }
                out * self.gain
            }
            LT | MT | HT => {
                let tm = &TOMS[self.inst - LT];
                let src = if trig { 1.0 } else { f32::MIN };
                let acc = if trig { self.vacc * h * self.k_acc } else { f32::MIN };
                let v1 = self.pitch.step(src, 0.0);
                let v2 = self.pitch2.step(src, 0.0);
                // the VCOs wait for the end of the 2 ms trigger pulse; until then their levels are heard standing
                let run = if t < cal("tom_wait", [0.002257, 0.002162, 0.001952][self.inst - LT]) { 0.0 } else { 1.0 };
                let f = run * pot(&tm.f0, self.tune) * (1.0 + tm.a * cal("tom_a", [1.741, 1.565, 1.562][self.inst - LT]) * v1 + tm.b * v2);
                // VCO-1, VCO-2 (C 0.033 µF: 0.667 ×), VCO-3 (C 0.012 µF: 1.833 ×)
                let fs = [f, f * (0.022 / 0.033), f * (0.022 / 0.012)];
                let mut s = [0.0f32; 3];
                // C24 0.01 µF keeps Q18 on for a while: R102 1 k beside R103 10 k drives VCO-1's diodes harder, so it
                // starts nearly square
                self.clamp[0].gi = if t < cal("tom_sq", [0.003, 0.01512, 0.01397][self.inst - LT]) { 1.0 / 909.0 } else { 1.0 / 10e3 };
                for i in 0..3 {
                    s[i] = self.clamp[i].run(self.vco[i].step(fs[i], dt) * self.vth);
                }
                // DECAY capacitor: drained by its resistors and Q20's base, fed by ENV1 through R108
                let e1 = self.env[1].v;
                let i108 = (e1 - self.env[0].v) / 220e3;
                let i100 = (self.env[0].v - self.v21) / 100e3;
                let ve = self.env[0].step(acc, self.vca[1].ib - i108 + i100);
                self.v21 = if acc - VD > self.v21 { acc - VD } else { self.v21 * (1.0 - self.k21[1]) + i100 * 100e3 * self.k21[0] };
                self.vca[1].base(ve);
                // ENV1: charged by TRIG, then let down toward the DECAY capacitor through R108 220k
                if acc - VD > e1 {
                    self.env[1].step(acc, self.vca[0].ib);
                } else {
                    let vinf = ve - self.vca[0].ib * 220e3;
                    self.env[1].v = vinf + (e1 - vinf) * self.k1;
                }
                self.vca[0].base(self.env[1].v);
                let hiss = self.f[0].run(noise) * self.env[3].v * cal("tom_n", [0.003685, 0.003887, 0.003503][self.inst - LT]);
                let v3 = self.env[2].step(acc, self.vca[2].ib);
                self.vca[2].base(v3);
                let mut out = 0.0;
                // emitters towards the oscillators, as in the snare
                let tor = -1.0f32;
                for i in 0..3 {
                    // the tom noise joins VCO-3 at its VCA (R114 22 k)
                    let v = s[i] * self.vce[i] + if i == 2 { hiss } else { 0.0 };
                    out += (tor * self.vca[i].emitter(tor * v) - self.vca[i].ib * cal("tom_dc", [-0.02937, 2.327, 1.729][self.inst - LT])) * self.lv[i];
                }
                self.env[3].step(if trig { h } else { f32::MIN }, 0.0);
                if t > 0.05 && self.quiet() {
                    self.live = false;
                }
                // IC18a, the output amplifier, clips at its supply
                (out * self.gain * self.tom_drive).tanh() / self.tom_drive.tanh()
            }
            RS => {
                // The trigger reaches the resonators' + inputs through C111 0.018 µF and D89 into 22 k + 22 k: a pulse
                // that dies away. Each passes it on and adds its ring (gain R1 / 2·R2 at the centre).
                let pulse = h * self.lv[0] * (-t / cal("rs_pt", 0.0002619)).exp();
                const PEAK: [f32; 3] = [330.0 / 4.4, 470.0 / 4.4, 470.0 / 4.4];
                let mut r = 0.0;
                for i in 0..3 {
                    r += (pulse + PEAK[i] * self.f[i].run(pulse)) * self.mix[i];
                }
                let v = self.clamp[0].run(r);
                let ib = self.vca[0].ib;
                let vc = self.env[0].step(acc, ib);
                self.vca[0].base(vc);
                if t > 0.05 && self.quiet() {
                    self.live = false;
                }
                // the emitter current also carries a little of the base current: the envelope's
                // low thump after the ringing
                let y = (self.vca[0].emitter(v * self.vce[0]) - self.vca[0].ib * cal("rs_dc", -1.0)) * self.gain;
                self.f[3].run(y)
            }
            _ => {
                // The multivibrator's pulses; after the fourth the reverb VCA takes over. Each pulse is a sharp
                // edge that falls quickly, then a softer tail.
                let k = CP_AT.iter().rposition(|&a| t >= a).unwrap_or(0);
                let u = t - CP_AT[k];
                let (fast, slow, part) = if k < 3 { (cal("cp_t1", 0.0001468), cal("cp_t2", 0.006), cal("cp_part", 0.3161)) } else { (cal("cp_t3", 0.001762), cal("cp_t4", 0.02141), cal("cp_part2", 0.756)) };
                let e = self.mix[k] * h * ((1.0 - part) * (-u / fast).exp() + part * (-u / slow).exp()) * (u / 0.0001).min(1.0);
                let bp = self.f[0].run(noise);
                let ib = self.vca[0].ib;
                let vr = self.env[1].step(if k == 3 && u < 0.0002 { self.vacc * h } else { f32::MIN }, ib);
                self.vca[0].base(vr);
                let rev = self.vca[0].emitter(self.f[2].run(bp) * 0.05) * self.gain * self.lv[0];
                let y = self.cap[0].run(bp) * e * 1.4;
                let y = self.cap[1].run(y) + rev;
                let y = self.f[4].run(y);
                if t > 0.15 && self.quiet() {
                    self.live = false;
                }
                (y * 1.6).tanh() * 2.0
            }
        };
        // output coupling capacitor, the mixer resistor and the buffer's supply rails
        // the output amplifier's swing ends abruptly at its supply rails (scaled to ±4 here); the
        // rim shot's clipping is in its transistor VCA, whose swing is a multiple of its base
        // current, so the accent raises it
        let c = self.clip;
        let y = self.out_hp.run(if matches!(self.inst, LT | MT | HT | BD) { y } else { -y }) * 0.25 / c;
        let y = if y.abs() < 0.8 { y } else { y.signum() * (0.8 + 0.2 * ((y.abs() - 0.8) / 0.2).tanh()) };
        4.0 * y * c * OUT_TRIM[self.inst]
    }
}
