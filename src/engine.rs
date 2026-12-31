// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! Patterns, kits, banks and the step sequencer that plays them.

use crate::synth::*;
use serde::{Deserialize, Serialize};

pub const NI: usize = 11;
/// Per-instrument output trim so the default kit matches the original's recorded levels.
const TRIM: [f32; NI] = [0.49, 0.93, 0.68, 0.84, 0.78, 0.86, 0.88, 0.71, 0.62, 0.43, 1.25];
/// Rows in a variation: 0 = total accent, 1..=11 = instruments.
pub const NROWS: usize = 12;
pub const NSLOTS: usize = 128;

pub const INST_NAMES: [&str; NI] = [
    "BASS DRUM", "SNARE DRUM", "LOW TOM", "MID TOM", "HI TOM", "RIM SHOT", "HAND CLAP", "CLOSED HIHAT", "OPEN HIHAT", "CRASH CYMBAL", "RIDE CYMBAL",
];
pub const SHORT_NAMES: [&str; NI] = ["BD", "SD", "LT", "MT", "HT", "RS", "CP", "CH", "OH", "CC", "RC"];

/// Steps per quarter note for each SCALE setting: 16th, 8th triplet, 32nd, 16th triplet.
pub const SCALE_PER_QUARTER: [f64; 4] = [4.0, 3.0, 8.0, 6.0];
pub const SCALE_NAMES: [&str; 4] = ["1/16", "1/8 TRIPLET", "1/32", "1/16 TRIPLET"];
/// FLAM TYPE 1..9: 0 ms, then 20..48 ms in 4 ms steps.
mod rows_serde {
    use super::{Step, NROWS};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(rows: &Vec<[Step; 16]>, s: S) -> Result<S::Ok, S::Error> {
        if rows.iter().all(|r| r.iter().all(|st| !st.on)) {
            return Vec::<String>::new().serialize(s);
        }
        let v: Vec<String> = rows.iter().map(|r| r.iter().map(crate::tools::step_char).collect()).collect();
        v.serialize(s)
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Rows {
        Text(Vec<String>),
        Full(Vec<[Step; 16]>),
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<[Step; 16]>, D::Error> {
        let mut v = match Rows::deserialize(d)? {
            Rows::Full(v) => v,
            Rows::Text(v) => v
                .iter()
                .map(|s| {
                    let mut r = [Step::default(); 16];
                    for (i, c) in s.chars().take(16).enumerate() {
                        r[i] = crate::tools::char_step(c);
                    }
                    r
                })
                .collect(),
        };
        v.resize(NROWS, [Step::default(); 16]);
        Ok(v)
    }
}

pub fn flam_ms(t: u8) -> f64 {
    if t == 0 {
        0.0
    } else {
        20.0 + 4.0 * (t as f64 - 1.0)
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Step {
    pub on: bool,
    pub weak: bool,
    pub flam: bool,
    /// 0 = none, 1 = duplets, 2 = triplets, 3 = quadruplets
    pub sub: u8,
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Variation {
    /// saved compactly: one 16-character row per instrument (as in bank files); an empty variation saves nothing
    #[serde(with = "rows_serde")]
    pub steps: Vec<[Step; 16]>,
    pub last: [u8; NROWS],
}

impl Default for Variation {
    fn default() -> Self {
        Variation { steps: vec![[Step::default(); 16]; NROWS], last: [16; NROWS] }
    }
}

impl Variation {
    pub fn is_empty(&self) -> bool {
        self.steps.iter().all(|r| r.iter().all(|s| !s.on))
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Pattern {
    pub name: String,
    pub vars: Vec<Variation>,
    pub scale: u8,
    pub flam_type: u8,
    pub sub_type: u8,
    /// per-instrument shuffle (0..1, full by default as in the original), multiplied with the SHUFFLE knob
    pub shuffle: [f32; NI],
    /// tempo and SHUFFLE knob that come with the pattern (the CLASSICS bank); None = keep the current ones
    #[serde(default)]
    pub tempo: Option<f32>,
    #[serde(default)]
    pub swing: Option<f32>,
}

impl Default for Pattern {
    fn default() -> Self {
        Pattern { name: "INIT PATTERN".into(), vars: vec![Variation::default(); 8], scale: 0, flam_type: 4, sub_type: 1, shuffle: [1.0; NI], tempo: None, swing: None }
    }
}

impl Song {
    /// Makes `p` the current pattern; a pattern that carries a tempo / shuffle sets them too.
    pub fn take_pattern(&mut self, p: Pattern) {
        if let Some(t) = p.tempo {
            self.tempo = t.clamp(40.0, 300.0);
        }
        if let Some(sw) = p.swing {
            self.shuffle = sw.clamp(0.0, 1.0);
        }
        self.pattern = p;
    }

    /// The current pattern as it is written to memory (a pattern with its own tempo keeps the current one).
    pub fn pattern_to_write(&self) -> Pattern {
        let mut p = self.pattern.clone();
        if p.tempo.is_some() {
            p.tempo = Some(self.tempo);
        }
        if p.swing.is_some() {
            p.swing = Some(self.shuffle);
        }
        p
    }

    /// Adds the built-in banks a saved song from an older version doesn't have yet.
    pub fn add_missing_banks(&mut self) {
        if !self.banks.iter().any(|b| b.name == CLASSICS) {
            self.banks.push(classics_bank());
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Kit {
    pub name: String,
    pub accent: f32,
    pub tune: [f32; NI],
    pub level: [f32; NI],
    pub decay: [f32; NI],
    pub attack: f32,
    pub tone: f32,
    pub snappy: f32,
    pub gain: [f32; NI],
    pub pan: [f32; NI],
}

impl Default for Kit {
    fn default() -> Self {
        // factory values read from the original plug-in's parameters
        Kit {
            name: "INIT KIT".into(),
            accent: 0.0,
            tune: [0.5; NI],
            level: [0.863, 0.8, 0.706, 0.706, 0.706, 0.686, 0.8, 0.8, 0.8, 0.8, 0.8],
            decay: [0.5; NI],
            attack: 0.5,
            tone: 0.5,
            snappy: 0.5,
            gain: [0.5; NI],
            // the jack board's mixing resistors (service manual p.12): 8.2 k / 15 k for LT, HT, the hats and the ride,
            // 12 k / 10 k for the crash, 12 k / 12 k for the rest
            pan: [0.5, 0.5, 0.319, 0.5, 0.681, 0.5, 0.5, 0.681, 0.681, 0.558, 0.319],
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Bank {
    pub name: String,
    pub patterns: Vec<Pattern>,
    pub kits: Vec<Kit>,
}

impl Bank {
    pub fn empty(name: &str) -> Self {
        Bank { name: name.into(), patterns: vec![Pattern::default(); NSLOTS], kits: vec![Kit::default(); NSLOTS] }
    }
}

/// Every knob a MIDI CC or the mouse can move.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Debug)]
pub enum P {
    Accent,
    Volume,
    Shuffle,
    Tune(usize),
    Level(usize),
    Decay(usize),
    Attack,
    Tone,
    Snappy,
    Gain(usize),
    Pan(usize),
}

pub fn default_cc_map() -> Vec<(u8, P)> {
    vec![
        (7, P::Volume),
        (9, P::Shuffle),
        (20, P::Tune(BD)),
        (21, P::Attack),
        (23, P::Decay(BD)),
        (24, P::Level(BD)),
        (25, P::Tune(SD)),
        (26, P::Snappy),
        (28, P::Tone),
        (29, P::Level(SD)),
        (46, P::Tune(LT)),
        (47, P::Decay(LT)),
        (48, P::Level(LT)),
        (49, P::Tune(MT)),
        (50, P::Decay(MT)),
        (51, P::Level(MT)),
        (52, P::Tune(HT)),
        (53, P::Decay(HT)),
        (54, P::Level(HT)),
        (57, P::Level(RS)),
        (60, P::Level(CP)),
        (62, P::Decay(CH)),
        (63, P::Level(CH)),
        (71, P::Accent),
        (81, P::Decay(OH)),
        (82, P::Level(OH)),
        (83, P::Tune(CC)),
        (85, P::Level(CC)),
        (86, P::Tune(RC)),
        (88, P::Level(RC)),
    ]
}

/// Everything that is saved between sessions.
#[derive(Clone, Serialize, Deserialize)]
pub struct Song {
    pub banks: Vec<Bank>,
    pub bank: usize,
    pub pat_slot: usize,
    pub kit_slot: usize,
    pub pattern: Pattern,
    pub kit: Kit,
    pub tempo: f32,
    pub volume: f32,
    pub shuffle: f32,
    pub compact: bool,
    pub cc_map: Vec<(u8, P)>,
    /// OPTION > Sub Output: instruments sent to their own audio file when exporting
    #[serde(default)]
    pub sub_out: [bool; NI],
    /// OPTION > Setup: invert the mouse-wheel direction on knobs
    #[serde(default)]
    pub invert_wheel: bool,
    /// OPTION > Optimize for Lower CPU Usage (redraw the panel less often)
    #[serde(default)]
    pub low_cpu: bool,
    /// OPTION > Position Lock to DAW: start, stop and move with the DAW. Off: START / STOP and TEMPO
    /// on the panel run the pattern, whatever the DAW does.
    #[serde(default = "yes")]
    pub daw_lock: bool,
    /// SETUP > VOICE MODEL: true = modelled on real hardware (default), false = the 1.0-1.1 sound
    #[serde(default = "yes")]
    pub hardware_voicing: bool,
    /// SETUP > VOICE MODEL: with the measured voicing, build the analogue voices from their
    /// circuits (circuit.rs) instead of playing the measured curves back
    #[serde(default = "yes")]
    pub circuit_voicing: bool,
}

fn yes() -> bool {
    true
}

/// Accent boost measured on the original hardware (level of the first 50 ms, dB) for TOTAL ACCENT 0, 20 … 100 %,
/// and how strongly each instrument follows it (BD SD LT MT HT RS CP CH OH CC RC).
const HW_ACCENT_DB: [f32; 6] = [0.0, 1.1, 2.3, 4.0, 5.6, 6.3];
const HW_ACCENT_SCALE: [f32; NI] = [1.06, 0.97, 1.1, 1.1, 1.1, 0.52, 0.79, 1.1, 1.1, 1.25, 1.25];

/// Measured voicing: the instruments' levels against the bass drum as on the original hardware (dB → gain):
/// BD 0, SD +1.0, LT -1.1, MT -2.3, HT -1.0, RS -0.3, CP +5.7, CH +13.4, OH +5.7, CC +1.3, RC -1.7 dB.
const HW_TRIM: [f32; NI] = [1.0, 1.122, 0.881, 0.767, 0.891, 0.967, 1.93, 3.42, 1.53, 1.161, 0.822];

pub fn hw_accent_gain(a: f32, inst: usize) -> f32 {
    let x = a.clamp(0.0, 1.0) * 5.0;
    let i = (x.floor() as usize).min(4);
    let db = HW_ACCENT_DB[i] + (HW_ACCENT_DB[i + 1] - HW_ACCENT_DB[i]) * (x - i as f32);
    10f32.powf(db * HW_ACCENT_SCALE[inst] / 20.0)
}

impl Default for Song {
    fn default() -> Self {
        let bank = factory_bank();
        let pattern = bank.patterns[0].clone();
        let kit = bank.kits[0].clone();
        Song {
            banks: vec![bank, classics_bank()],
            bank: 0,
            pat_slot: 0,
            kit_slot: 0,
            pattern,
            kit,
            tempo: 125.0,
            volume: 0.85,
            shuffle: 0.0,
            compact: false,
            cc_map: default_cc_map(),
            sub_out: [false; NI],
            invert_wheel: false,
            low_cpu: false,
            daw_lock: true,
            hardware_voicing: true,
            circuit_voicing: true,
        }
    }
}

pub struct Engine {
    pub song: Song,
    pub sr: f32,
    voices: Vec<Voice>,
    pub playing: bool,
    /// step counter inside the current measure of the playing variation
    pub tick: u64,
    pos: f64,
    next_tick_at: f64,
    events: Vec<(f64, usize, f32)>,
    /// variations chosen with the A–H buttons (played in order)
    pub play_vars: Vec<usize>,
    pub chain_idx: usize,
    pub pending_vars: Option<Vec<usize>>,
    pub cur_var: usize,
    /// which step each row is on (for the lights), -1 when stopped
    pub row_step: [i32; NROWS],
    pub mute: [bool; NI],
    pub solo: [bool; NI],
    /// time of the last hit of each instrument, in seconds of engine time
    pub last_hit: [f64; NI],
    pub peak: f32,
    pub midi_learn: Option<P>,
    pub midi_note_vars: bool,
    /// the DAW's tempo while it is playing (plug-in only)
    pub host_tempo: Option<f32>,
    host_was_playing: bool,
    /// the one noise generator of the machine, shared by the voices that use noise
    noise: Noise,
}

impl Engine {
    pub fn new(song: Song, sr: f32) -> Self {
        // read any hi-hat / cymbal recordings now, not on the audio thread
        let _ = crate::samples::get();
        Engine {
            song,
            sr,
            voices: (0..NI).map(|i| Voice::new(i, sr)).collect(),
            playing: false,
            tick: 0,
            pos: 0.0,
            next_tick_at: 0.0,
            events: Vec::new(),
            play_vars: vec![0],
            chain_idx: 0,
            pending_vars: None,
            cur_var: 0,
            row_step: [-1; NROWS],
            mute: [false; NI],
            solo: [false; NI],
            last_hit: [-10.0; NI],
            peak: 0.0,
            midi_learn: None,
            midi_note_vars: false,
            host_tempo: None,
            host_was_playing: false,
            noise: Noise(0x2545_F491),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr - self.sr).abs() > 0.5 {
            self.sr = sr;
            self.voices = (0..NI).map(|i| Voice::new(i, sr)).collect();
        }
    }

    pub fn now(&self) -> f64 {
        self.pos / self.sr as f64
    }

    pub fn get(&self, p: P) -> f32 {
        let k = &self.song.kit;
        match p {
            P::Accent => k.accent,
            P::Volume => self.song.volume,
            P::Shuffle => self.song.shuffle,
            P::Tune(i) => k.tune[i],
            P::Level(i) => k.level[i],
            P::Decay(i) => k.decay[i],
            P::Attack => k.attack,
            P::Tone => k.tone,
            P::Snappy => k.snappy,
            P::Gain(i) => k.gain[i],
            P::Pan(i) => k.pan[i],
        }
    }

    pub fn set(&mut self, p: P, v: f32) {
        let v = v.clamp(0.0, 1.0);
        let k = &mut self.song.kit;
        match p {
            P::Accent => k.accent = v,
            P::Volume => self.song.volume = v,
            P::Shuffle => self.song.shuffle = v,
            P::Tune(i) => k.tune[i] = v,
            P::Level(i) => k.level[i] = v,
            P::Decay(i) => k.decay[i] = v,
            P::Attack => k.attack = v,
            P::Tone => k.tone = v,
            P::Snappy => k.snappy = v,
            P::Gain(i) => k.gain[i] = v,
            P::Pan(i) => k.pan[i] = v,
        }
    }

    pub fn default_of(p: P) -> f32 {
        let k = Kit::default();
        match p {
            P::Accent => k.accent,
            P::Volume => 0.85,
            P::Shuffle => 0.0,
            P::Tune(i) => k.tune[i],
            P::Level(i) => k.level[i],
            P::Decay(i) => k.decay[i],
            P::Attack => k.attack,
            P::Tone => k.tone,
            P::Snappy => k.snappy,
            P::Gain(i) => k.gain[i],
            P::Pan(i) => k.pan[i],
        }
    }

    pub fn start(&mut self) {
        if self.playing {
            return;
        }
        self.playing = true;
        self.tick = 0;
        self.chain_idx = 0;
        if let Some(p) = self.pending_vars.take() {
            self.play_vars = p;
        }
        self.cur_var = self.play_vars[0];
        self.next_tick_at = self.pos + 64.0;
        self.events.clear();
    }

    pub fn stop(&mut self) {
        self.playing = false;
        self.events.clear();
        self.row_step = [-1; NROWS];
        self.midi_note_vars = false;
    }

    /// Choose the variations to play (A–H buttons). While playing they start at the next measure.
    pub fn select_vars(&mut self, mut vars: Vec<usize>) {
        vars.sort();
        vars.dedup();
        if vars.is_empty() {
            return;
        }
        if self.playing {
            self.pending_vars = Some(vars);
        } else {
            self.play_vars = vars;
            self.chain_idx = 0;
            self.cur_var = self.play_vars[0];
        }
    }

    /// Variation switch from MIDI notes: right away.
    pub fn select_var_now(&mut self, v: usize) {
        self.play_vars = vec![v];
        self.pending_vars = None;
        self.chain_idx = 0;
        self.cur_var = v;
        if self.playing {
            self.midi_note_vars = true;
        }
    }

    /// The DAW's tempo while it plays the plug-in, otherwise the TEMPO display.
    pub fn tempo(&self) -> f32 {
        match self.host_tempo {
            Some(t) if self.host_was_playing => t.clamp(20.0, 400.0),
            _ => self.song.tempo.clamp(40.0, 300.0),
        }
    }

    fn step_len(&self) -> f64 {
        let spq = SCALE_PER_QUARTER[self.song.pattern.scale as usize % 4];
        60.0 / self.tempo() as f64 / spq * self.sr as f64
    }

    /// Plug-in: follow the DAW. `host` is (position in quarter notes, tempo) while the DAW plays.
    /// The pattern starts and stops with the DAW and stays locked to its bars, also after a loop or a jump.
    /// With "Position Lock to DAW" off, the DAW is ignored; switching it off while playing stops the pattern.
    pub fn sync_host(&mut self, host: Option<(f64, f64)>) {
        let host = if self.song.daw_lock { host } else { None };
        match host {
            Some((beats, tempo)) => {
                self.host_tempo = Some(tempo as f32);
                let first = !self.host_was_playing;
                self.host_was_playing = true;
                let spq = SCALE_PER_QUARTER[self.song.pattern.scale as usize % 4];
                let st = beats.max(0.0) * spq;
                let next = (st - 1e-4).ceil().max(0.0);
                let delay = ((next - st).max(0.0)) * self.step_len();
                if first {
                    self.playing = false;
                    self.start();
                    let m = self.measure_len().max(1);
                    let n = next as u64;
                    self.chain_idx = ((n / m) as usize) % self.play_vars.len().max(1);
                    self.cur_var = self.play_vars[self.chain_idx];
                    self.tick = n % self.measure_len().max(1);
                    self.next_tick_at = self.pos + delay;
                } else if self.playing {
                    let m = self.measure_len().max(1);
                    let want = next as u64 % m;
                    let off = (self.next_tick_at - (self.pos + delay)).abs();
                    if self.tick % m != want || off > 0.25 * self.step_len() {
                        self.events.clear();
                        self.tick = want;
                        self.next_tick_at = self.pos + delay;
                    }
                }
            }
            None => {
                if self.host_was_playing {
                    self.host_was_playing = false;
                    self.host_tempo = None;
                    self.stop();
                }
            }
        }
    }

    fn measure_len(&self) -> u64 {
        let v = &self.song.pattern.vars[self.cur_var];
        v.last.iter().copied().max().unwrap_or(16).max(1) as u64
    }

    pub fn audible(&self, i: usize) -> bool {
        if self.solo.iter().any(|&s| s) {
            self.solo[i]
        } else {
            !self.mute[i]
        }
    }

    fn do_tick(&mut self) {
        if self.tick >= self.measure_len() {
            self.tick = 0;
            if let Some(p) = self.pending_vars.take() {
                self.play_vars = p;
                self.chain_idx = 0;
            } else {
                self.chain_idx = (self.chain_idx + 1) % self.play_vars.len().max(1);
            }
            self.cur_var = self.play_vars[self.chain_idx.min(self.play_vars.len() - 1)];
        }
        let step_len = self.step_len();
        let start = self.next_tick_at;
        let pat = &self.song.pattern;
        let var = &pat.vars[self.cur_var];
        let t = self.tick as usize;
        let mut row_step = [0i32; NROWS];
        for r in 0..NROWS {
            row_step[r] = (t % var.last[r].max(1) as usize) as i32;
        }
        let accent = var.steps[0][row_step[0] as usize].on;
        let accent_weak = var.steps[0][row_step[0] as usize].weak;
        let mut new_events = Vec::new();
        for i in 0..NI {
            let s = row_step[i + 1] as usize;
            let st = var.steps[i + 1][s];
            if !st.on {
                continue;
            }
            let mut vel = if st.weak { 0.5 } else { 0.78 };
            if accent {
                let a = self.song.kit.accent * if accent_weak { 0.5 } else { 1.0 };
                vel *= if self.song.hardware_voicing { hw_accent_gain(a, i) } else { 1.0 + 0.75 * a };
            }
            // shuffle delays every second step
            let mut at = start;
            if s % 2 == 1 {
                // the original hardware has 7 shuffle positions, 2 of its 24 clocks per 16th each (measured)
                let sh = if self.song.hardware_voicing { (self.song.shuffle * 6.0).round() / 6.0 } else { self.song.shuffle };
                at += step_len * 0.5 * (sh * pat.shuffle[i]) as f64;
            }
            if st.sub > 0 {
                let n = st.sub as usize + 1;
                for k in 0..n {
                    new_events.push((at + step_len * k as f64 / n as f64, i, if k == 0 { vel } else { vel * 0.85 }));
                }
            } else if st.flam {
                let gap = flam_ms(pat.flam_type) * self.sr as f64 / 1000.0;
                new_events.push((at, i, vel * if self.song.hardware_voicing { 0.5 } else { 0.6 }));
                new_events.push((at + gap, i, vel));
            } else {
                new_events.push((at, i, vel));
            }
        }
        self.row_step = row_step;
        self.events.extend(new_events);
        self.tick += 1;
        self.next_tick_at += step_len;
    }

    pub fn hit(&mut self, i: usize, vel: f32) {
        let k = &self.song.kit;
        let p = HitParams { tune: k.tune[i], decay: k.decay[i], attack: k.attack, tone: k.tone, snappy: k.snappy, hw: self.song.hardware_voicing, circuit: self.song.hardware_voicing && self.song.circuit_voicing };
        if i == CH {
            self.voices[OH].choke();
        }
        self.voices[i].trigger(vel, p);
        self.last_hit[i] = self.now();
    }

    pub fn render_stereo(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.render(l, r, &mut []);
    }

    /// Renders the main mix into `l`/`r`. With one stereo pair per instrument in `subs`, the instruments
    /// set to SUB OUTPUT play there instead of in the main mix (the DAW's extra outputs).
    pub fn render(&mut self, l: &mut [f32], r: &mut [f32], subs: &mut [(&mut [f32], &mut [f32])]) {
        let routed: [bool; NI] = std::array::from_fn(|i| subs.len() == NI && self.song.sub_out[i]);
        for (a, b) in subs.iter_mut() {
            a.fill(0.0);
            b.fill(0.0);
        }
        let mut gl = [0.0f32; NI];
        let mut gr = [0.0f32; NI];
        for i in 0..NI {
            let k = &self.song.kit;
            let level = k.level[i] * k.level[i] * 1.15 * TRIM[i] * if self.song.hardware_voicing { HW_TRIM[i] } else { 1.0 };
            let gain_db = (k.gain[i] - 0.5) * 24.0;
            let g = level * 10f32.powf(gain_db / 20.0) * if self.audible(i) { 1.0 } else { 0.0 };
            let pan = k.pan[i] * std::f32::consts::FRAC_PI_2;
            gl[i] = g * pan.cos() * std::f32::consts::SQRT_2;
            gr[i] = g * pan.sin() * std::f32::consts::SQRT_2;
        }
        let vol = self.song.volume * self.song.volume * 0.9;
        let mut peak = self.peak * 0.97f32.powi((l.len() / 64) as i32);
        for n in 0..l.len() {
            if self.playing {
                while self.pos >= self.next_tick_at {
                    self.do_tick();
                }
            }
            if !self.events.is_empty() {
                let pos = self.pos;
                let mut fire = Vec::new();
                self.events.retain(|e| {
                    if e.0 <= pos {
                        fire.push((e.1, e.2));
                        false
                    } else {
                        true
                    }
                });
                for (i, v) in fire {
                    self.hit(i, v);
                }
            }
            let (mut a, mut b) = (0.0, 0.0);
            let shared = self.noise.next();
            for i in 0..NI {
                if self.voices[i].active() {
                    self.voices[i].shared_noise = shared;
                    let s = self.voices[i].next();
                    if routed[i] {
                        subs[i].0[n] = soft(s * gl[i] * vol);
                        subs[i].1[n] = soft(s * gr[i] * vol);
                    } else {
                        a += s * gl[i];
                        b += s * gr[i];
                    }
                }
            }
            let a = soft(a * vol);
            let b = soft(b * vol);
            peak = peak.max(a.abs()).max(b.abs());
            l[n] = a;
            r[n] = b;
            self.pos += 1.0;
        }
        self.peak = peak;
    }

    pub fn midi_note(&mut self, note: u8, vel: u8) {
        let v = 0.35 + 0.75 * vel as f32 / 127.0;
        let inst = match note {
            24..=31 => {
                self.select_var_now((note - 24) as usize);
                return;
            }
            32 => {
                self.start();
                return;
            }
            33 => {
                self.stop();
                return;
            }
            35 | 36 => BD,
            37 => RS,
            38 | 40 => SD,
            39 => CP,
            42 | 44 => CH,
            41 | 43 => LT,
            46 => OH,
            45 | 47 => MT,
            49 => CC,
            48 | 50 => HT,
            51 => RC,
            _ => return,
        };
        self.hit(inst, v);
    }

    pub fn midi_cc(&mut self, cc: u8, val: u8) {
        if let Some(p) = self.midi_learn.take() {
            self.song.cc_map.retain(|(c, q)| *c != cc && *q != p);
            self.song.cc_map.push((cc, p));
        }
        let targets: Vec<P> = self.song.cc_map.iter().filter(|(c, _)| *c == cc).map(|(_, p)| *p).collect();
        for p in targets {
            self.set(p, val as f32 / 127.0);
        }
    }
}

#[inline]
fn soft(x: f32) -> f32 {
    if x.abs() < 0.8 {
        x
    } else {
        x.signum() * (0.8 + 0.2 * ((x.abs() - 0.8) / 0.2).tanh())
    }
}

// ---------------- factory content (original grooves written for this app) ----------------

fn row(s: &str) -> [Step; 16] {
    let mut out = [Step::default(); 16];
    for (i, c) in s.chars().filter(|c| !c.is_whitespace()).take(16).enumerate() {
        out[i] = match c {
            'x' | 'X' => Step { on: true, ..Default::default() },
            'w' => Step { on: true, weak: true, ..Default::default() },
            'f' => Step { on: true, flam: true, ..Default::default() },
            '2' => Step { on: true, sub: 1, ..Default::default() },
            '3' => Step { on: true, sub: 2, ..Default::default() },
            '4' => Step { on: true, sub: 3, ..Default::default() },
            _ => Step::default(),
        };
    }
    out
}

/// rows: (row index, steps) where row 0 = accent and 1..=11 = BD..RC
fn var(rows: &[(usize, &str)]) -> Variation {
    let mut v = Variation::default();
    for (r, s) in rows {
        v.steps[*r] = row(s);
    }
    v
}

const A: usize = 0;
const R_BD: usize = 1;
const R_SD: usize = 2;
const R_LT: usize = 3;
const R_MT: usize = 4;
const R_HT: usize = 5;
const R_RS: usize = 6;
const R_CP: usize = 7;
const R_CH: usize = 8;
const R_OH: usize = 9;
const R_CC: usize = 10;
const R_RC: usize = 11;

fn pattern(name: &str, vars: Vec<Variation>) -> Pattern {
    let mut p = Pattern { name: name.into(), ..Default::default() };
    for (i, v) in vars.into_iter().enumerate().take(8) {
        p.vars[i] = v;
    }
    p
}

pub fn factory_bank() -> Bank {
    let mut b = Bank::empty("FACTORY");
    let pats = vec![
        pattern(
            "HOUSE BASIC",
            vec![
                var(&[(A, "x...x...x...x..."), (R_BD, "x...x...x...x..."), (R_CP, "....x.......x..."), (R_OH, "..x...x...x...x."), (R_CH, "w.w.w.w.w.w.w.w.")]),
                var(&[(A, "x...x...x...x..."), (R_BD, "x...x...x...x..."), (R_CP, "....x.......x..."), (R_OH, "..x...x...x...x."), (R_CH, "w.wxw.wxw.wxw.wx"), (R_RS, "...x..x....x..x.")]),
                var(&[(A, "x...x...x...x..x"), (R_BD, "x...x...x...x..."), (R_SD, "....x.......x.xx"), (R_OH, "..x...x...x...x."), (R_RC, "x.x.x.x.x.x.x.x.")]),
                var(&[(A, "x...............") , (R_BD, "x...x...x...x..."), (R_SD, "....x...x.x.x2x4"), (R_CC, "x...............")]),
            ],
        ),
        pattern(
            "TECHNO DRIVE",
            vec![
                var(&[(A, "x...x...x...x..."), (R_BD, "x...x...x...x..."), (R_CH, "xwxwxwxwxwxwxwxw"), (R_OH, "..x...x...x...x."), (R_RC, "x.x.x.x.x.x.x.x."), (R_CP, "....x.......x...")]),
                var(&[(A, "x...x...x...x..."), (R_BD, "x...x...x...x..x"), (R_CH, "xwxwxwxwxwxwxwxw"), (R_OH, "..x...x...x...x."), (R_LT, "...x......x....."), (R_CP, "....x.......x...")]),
            ],
        ),
        pattern(
            "ACID JACK",
            vec![
                var(&[(A, "x..x..x...x..x.."), (R_BD, "x..x..x...x..x.."), (R_SD, "....x.......x..x"), (R_CH, "x.xxx.xxx.xxx.xx"), (R_CP, "....x.......x...")]),
                var(&[(A, "x..x..x...x..x.."), (R_BD, "x..x..x...x..x.."), (R_SD, "....x..x....x.xx"), (R_OH, "..x...x...x...x."), (R_CP, "....x.......x...")]),
            ],
        ),
        pattern(
            "DETROIT LINE",
            vec![var(&[(A, "x...x...x...x..."), (R_BD, "x...x...x...x..."), (R_CP, "....x.......x..."), (R_CH, "xwxwxwxwxwxwxwxw"), (R_RS, "..x..x....x..x.."), (R_MT, "......x........."), (R_RC, "..x...x...x...x.")])],
        ),
        pattern(
            "ELECTRO FUNK",
            vec![var(&[(A, "x.....x...x....."), (R_BD, "x.....x...x....."), (R_SD, "....x.......x..."), (R_CP, "....x.......x..."), (R_CH, "x.x.x.x.x.x.x.x."), (R_HT, "..........x...x.")])],
        ),
        pattern(
            "BREAKBEAT",
            vec![var(&[(A, "x.........x....."), (R_BD, "x.........x.x..."), (R_SD, "....x..x.x..x..x"), (R_CH, "x.x.x.x.x.x.x.x."), (R_OH, "..............x.")])],
        ),
        pattern(
            "SNARE ROLL",
            vec![var(&[(A, "x...x...x...x.x."), (R_BD, "x...x...x...x..."), (R_SD, "x.x.x.x.xxxx2343"), (R_CC, "x...............")])],
        ),
        pattern(
            "TOM FILL",
            vec![var(&[(A, "x.......x.x.x.x."), (R_BD, "x...x...x...x..."), (R_HT, "x.x.x..........."), (R_MT, "......x.x.x....."), (R_LT, "...........x.x.x"), (R_CH, "x.x.x.x.........")])],
        ),
    ];
    for (i, p) in pats.into_iter().enumerate() {
        b.patterns[i] = p;
    }
    let mut kits = Vec::new();
    let std = Kit { name: "STANDARD".into(), ..Default::default() };
    kits.push(std.clone());
    let mut k = std.clone();
    k.name = "HARD KICK".into();
    k.attack = 0.9;
    k.decay[BD] = 0.75;
    k.tune[BD] = 0.65;
    k.level[BD] = 0.9;
    kits.push(k);
    let mut k = std.clone();
    k.name = "SHORT & TIGHT".into();
    k.decay = [0.2; NI];
    k.decay[CH] = 0.15;
    k.snappy = 0.35;
    kits.push(k);
    let mut k = std.clone();
    k.name = "LONG BOOM".into();
    k.decay[BD] = 1.0;
    k.tune[BD] = 0.25;
    k.attack = 0.2;
    kits.push(k);
    let mut k = std.clone();
    k.name = "BRIGHT SNARE".into();
    k.tone = 0.9;
    k.snappy = 0.9;
    k.tune[SD] = 0.7;
    kits.push(k);
    let mut k = std.clone();
    k.name = "DEEP TOMS".into();
    k.tune[LT] = 0.15;
    k.tune[MT] = 0.2;
    k.tune[HT] = 0.25;
    k.decay[LT] = 0.85;
    k.decay[MT] = 0.85;
    k.decay[HT] = 0.85;
    kits.push(k);
    let mut k = std.clone();
    k.name = "OPEN HATS".into();
    k.decay[OH] = 0.9;
    k.decay[CH] = 0.7;
    k.level[OH] = 0.9;
    kits.push(k);
    let mut k = std.clone();
    k.name = "WIDE STEREO".into();
    k.pan = [0.5, 0.45, 0.2, 0.5, 0.8, 0.35, 0.6, 0.65, 0.7, 0.3, 0.75];
    kits.push(k);
    for (i, k) in kits.into_iter().enumerate() {
        b.kits[i] = k;
    }
    b
}

// ---------------- CLASSICS: well-known drum-machine grooves ----------------
// Drum patterns in the styles classic drum machines made famous (Chicago house, acid, Detroit techno, garage,
// trance, gabber, breaks...). Each one carries its usual tempo and swing.

pub const CLASSICS: &str = "CLASSICS";

fn classic(name: &str, tempo: f32, swing: f32, vars: Vec<Variation>) -> Pattern {
    let mut p = pattern(name, vars);
    p.tempo = Some(tempo);
    p.swing = Some(swing);
    p
}

pub fn classics_bank() -> Bank {
    let mut b = Bank::empty(CLASSICS);
    let four = "x...x...x...x...";
    let off = "..x...x...x...x.";
    let two_four = "....x.......x...";
    let pats = vec![
        classic("CHICAGO JACK", 122.0, 0.12, vec![
            var(&[(A, four), (R_BD, four), (R_CP, two_four), (R_OH, off), (R_CH, "w...w...w...w...")]),
            var(&[(A, four), (R_BD, four), (R_CP, two_four), (R_OH, off), (R_CH, "w..ww..ww..ww..w"), (R_RS, "...x..x.....x...")]),
            var(&[(A, "x...x...x...x.x."), (R_BD, four), (R_CP, "....x.......x.x."), (R_OH, off), (R_SD, "............x.xx")]),
        ]),
        classic("ACID TRAX", 120.0, 0.0, vec![
            var(&[(A, four), (R_BD, four), (R_CP, two_four), (R_CH, "xwxwxwxwxwxwxwxw")]),
            var(&[(A, four), (R_BD, four), (R_SD, "....x.......x..x"), (R_CP, two_four), (R_CH, "xwxwxwxwxwxwxwxw"), (R_OH, "..............x.")]),
            var(&[(A, "x...x...x...x..."), (R_BD, "x...x...x...x.x."), (R_SD, "....x..x....x.xx"), (R_CH, "xwxwxwxwxwxwxwxw")]),
        ]),
        classic("DETROIT TECHNO", 128.0, 0.08, vec![
            var(&[(A, four), (R_BD, four), (R_CP, two_four), (R_CH, off), (R_RC, "x.x.x.x.x.x.x.x.")]),
            var(&[(A, four), (R_BD, four), (R_CP, two_four), (R_CH, off), (R_RC, "x.x.x.x.x.x.x.x."), (R_RS, "...x.....x....x."), (R_MT, "......x.........")]),
            var(&[(A, four), (R_BD, four), (R_CP, "....x.......x..x"), (R_OH, off), (R_RC, "xwxwxwxwxwxwxwxw"), (R_LT, "...........x..x.")]),
        ]),
        classic("DEEP HOUSE", 120.0, 0.28, vec![
            var(&[(A, four), (R_BD, four), (R_CP, two_four), (R_RS, "..x..x.....x..x."), (R_CH, "w.w.w.w.w.w.w.w.")]),
            var(&[(A, four), (R_BD, four), (R_CP, two_four), (R_RS, "..x..x..x..x..x."), (R_OH, off), (R_CH, "w...w...w...w...")]),
        ]),
        classic("GARAGE 2-STEP", 132.0, 0.45, vec![
            var(&[(A, "x.........x....."), (R_BD, "x.........x....."), (R_SD, two_four), (R_RS, "......x.......x."), (R_CH, "..x.x.x...x.x.x.")]),
            var(&[(A, "x......x..x....."), (R_BD, "x......x..x....."), (R_SD, two_four), (R_CP, two_four), (R_CH, "x.x.x.x.x.x.x.x."), (R_OH, "..............x.")]),
        ]),
        classic("SPEED GARAGE", 130.0, 0.35, vec![
            var(&[(A, four), (R_BD, four), (R_CP, two_four), (R_OH, off), (R_RS, "...x..x....x..x."), (R_CH, "w...w...w...w...")]),
            var(&[(A, four), (R_BD, "x...x...x...x..x"), (R_SD, "....x.......x.x."), (R_OH, off), (R_RS, "...x..x....x..x.")]),
        ]),
        classic("HARD TECHNO", 142.0, 0.0, vec![
            var(&[(A, four), (R_BD, four), (R_CH, "xwxwxwxwxwxwxwxw"), (R_OH, off), (R_CP, two_four)]),
            var(&[(A, four), (R_BD, "x...x...x...x.xx"), (R_CH, "xwxwxwxwxwxwxwxw"), (R_OH, off), (R_CP, two_four), (R_RC, "x.x.x.x.x.x.x.x.")]),
            var(&[(A, "xxxxxxxxxxxxxxxx"), (R_BD, four), (R_SD, "xxxxxxxxxxxx4444"), (R_OH, off)]),
        ]),
        classic("MINIMAL", 126.0, 0.15, vec![
            var(&[(A, four), (R_BD, four), (R_RS, "..x.....x.x....."), (R_CH, "w.w.w.w.w.w.w.w.")]),
            var(&[(A, four), (R_BD, four), (R_RS, "..x..x..x.x...x."), (R_CH, off), (R_CP, "............x...")]),
        ]),
        classic("TRANCE 138", 138.0, 0.0, vec![
            var(&[(A, four), (R_BD, four), (R_OH, off), (R_CP, two_four), (R_CH, "w.w.w.w.w.w.w.w.")]),
            var(&[(A, four), (R_BD, four), (R_OH, off), (R_CP, two_four), (R_SD, "x.x.x.x.x.x.x.x.")]),
            var(&[(A, "x...x...x...x.x."), (R_BD, four), (R_SD, "xxxxxxxxxxxxxxxx"), (R_CC, "...............x")]),
            var(&[(A, four), (R_BD, four), (R_OH, off), (R_CP, two_four), (R_CC, "x...............")]),
        ]),
        classic("GABBER 180", 180.0, 0.0, vec![
            var(&[(A, four), (R_BD, four), (R_OH, off)]),
            var(&[(A, four), (R_BD, four), (R_OH, off), (R_CP, two_four)]),
            var(&[(A, "x...x...x...xxxx"), (R_BD, "x...x...x...xxxx"), (R_OH, off)]),
        ]),
        classic("HIP HOUSE", 118.0, 0.25, vec![
            var(&[(A, "x..x..x...x....."), (R_BD, "x..x..x...x..x.."), (R_CP, two_four), (R_CH, "x.x.x.x.x.x.x.x."), (R_OH, "..............x.")]),
            var(&[(A, "x..x..x...x....."), (R_BD, "x..x..x...x..x.."), (R_SD, two_four), (R_CP, two_four), (R_CH, "x.x.x.x.x.x.x.x."), (R_RS, ".......x......x.")]),
        ]),
        classic("NEW JACK SWING", 105.0, 0.55, vec![
            var(&[(A, "x...x.......x..."), (R_BD, "x......x..x....."), (R_SD, two_four), (R_CH, "x.x.x.x.x.x.x.x."), (R_RS, "......x.......x.")]),
            var(&[(A, "x...x.......x..."), (R_BD, "x.x....x..x..x.."), (R_SD, "....x.......x..x"), (R_CP, two_four), (R_CH, "x.x.x.x.x.x.x.x.")]),
        ]),
        classic("ELECTRO", 125.0, 0.05, vec![
            var(&[(A, "x.....x...x....."), (R_BD, "x.....x...x....."), (R_SD, two_four), (R_CH, "x.xxx.xxx.xxx.xx")]),
            var(&[(A, "x.....x...x....."), (R_BD, "x.....x...x..x.."), (R_SD, two_four), (R_CP, two_four), (R_CH, "x.xxx.xxx.xxx.xx"), (R_HT, "..........x...x."), (R_LT, "...............x")]),
        ]),
        classic("BIG BEAT BREAKS", 108.0, 0.2, vec![
            var(&[(A, "x...x.....x.x..."), (R_BD, "x.x.......x....."), (R_SD, "....x..x.x..x..."), (R_CH, "x.x.x.x.x.x.x.x."), (R_OH, "..............x.")]),
            var(&[(A, "x...x.....x.x..."), (R_BD, "x.x.......xx...."), (R_SD, "....x..x.x..x..x"), (R_CH, "x.x.x.x.x.x.x.x."), (R_CC, "x...............")]),
        ]),
        classic("JUNGLE 170", 170.0, 0.0, vec![
            var(&[(A, "x...x.....x.x..."), (R_BD, "x.x.......xx...."), (R_SD, "....x..x.x..x..x"), (R_CH, "x.x.x.x.x.x.x.x."), (R_RC, "x...x...x...x...")]),
            var(&[(A, "x...x.....x.x..."), (R_BD, "x.........x....."), (R_SD, "....x..x.x.xx..x"), (R_CH, "x.x.x.x.x.x.x.x."), (R_OH, "......x.........")]),
        ]),
        classic("EURODANCE", 135.0, 0.0, vec![
            var(&[(A, four), (R_BD, four), (R_OH, off), (R_CP, two_four), (R_SD, two_four), (R_CH, "w...w...w...w...")]),
            var(&[(A, "x...x...x...x.x."), (R_BD, four), (R_OH, off), (R_CP, two_four), (R_HT, "............x..."), (R_MT, ".............x.."), (R_LT, "..............x.")]),
        ]),
        classic("FRENCH HOUSE", 124.0, 0.1, vec![
            var(&[(A, four), (R_BD, four), (R_CP, two_four), (R_CH, "xwxwxwxwxwxwxwxw")]),
            var(&[(A, four), (R_BD, four), (R_CP, two_four), (R_CH, "xw.wxw.wxw.wxw.w"), (R_OH, off)]),
            var(&[(A, "x...............") , (R_BD, "x..............."), (R_CP, two_four), (R_CH, "xwxwxwxwxwxwxwxw"), (R_CC, "x...............")]),
        ]),
        classic("ITALO DISCO", 118.0, 0.0, vec![
            var(&[(A, four), (R_BD, four), (R_SD, two_four), (R_OH, off), (R_CH, "w...w...w...w...")]),
            var(&[(A, four), (R_BD, four), (R_SD, "....x.......x..."), (R_OH, off), (R_HT, "............x.x."), (R_MT, ".............x.x"), (R_CC, "x...............")]),
        ]),
        classic("TRIBAL TECHNO", 130.0, 0.2, vec![
            var(&[(A, four), (R_BD, four), (R_LT, "...x..x....x..x."), (R_MT, ".x.......x......"), (R_HT, "......x.....x..."), (R_RS, "..x...x...x...x."), (R_CH, off)]),
            var(&[(A, four), (R_BD, four), (R_LT, "...x..x.x..x..x."), (R_MT, ".x..x....x..x..."), (R_CP, two_four), (R_OH, off)]),
        ]),
        classic("AFRO HOUSE", 122.0, 0.3, vec![
            var(&[(A, four), (R_BD, four), (R_RS, "..x..x..x..x..x."), (R_LT, "......x.......x."), (R_CP, "....x......x....")]),
            var(&[(A, four), (R_BD, four), (R_RS, "..x..x..x..x..x."), (R_MT, "...x......x....."), (R_LT, "......x.......x."), (R_CH, off)]),
        ]),
        classic("DUB TECHNO", 120.0, 0.12, vec![
            var(&[(A, four), (R_BD, four), (R_RS, "......x.......x."), (R_CH, "w.w.w.w.w.w.w.w.")]),
            var(&[(A, four), (R_BD, four), (R_RS, "......x....x..x."), (R_OH, off), (R_CP, "............x...")]),
        ]),
        classic("UK HARDCORE", 165.0, 0.0, vec![
            var(&[(A, four), (R_BD, four), (R_OH, off), (R_CP, two_four), (R_CH, "xwxwxwxwxwxwxwxw")]),
            var(&[(A, "x...x...x...x.x."), (R_BD, four), (R_SD, "....x..x.x..x.xx"), (R_OH, off)]),
        ]),
        classic("SNARE ROLL BUILD", 128.0, 0.0, vec![
            var(&[(A, four), (R_BD, four), (R_SD, "x...x...x...x...")]),
            var(&[(A, four), (R_BD, four), (R_SD, "x.x.x.x.x.x.x.x.")]),
            var(&[(A, "x.x.x.x.x.x.x.x."), (R_BD, four), (R_SD, "xxxxxxxxxxxxxxxx")]),
            var(&[(A, "xxxxxxxxxxxxxxxx"), (R_BD, four), (R_SD, "2222222244444444")]),
            var(&[(A, four), (R_BD, four), (R_CC, "x..............."), (R_OH, off), (R_CP, two_four)]),
        ]),
        classic("TOM FILL", 128.0, 0.0, vec![
            var(&[(A, "x...x...x...x..."), (R_BD, four), (R_HT, "x.x.x..........."), (R_MT, "......x.x.x....."), (R_LT, "............x.x.")]),
            var(&[(A, "x.x.x.x.x.x.x.x."), (R_BD, four), (R_HT, "xxxx............"), (R_MT, "....xxxx........"), (R_LT, "........xxxx2222")]),
        ]),
    ];
    for (i, p) in pats.into_iter().enumerate() {
        b.patterns[i] = p;
    }
    let std = Kit { name: "CLASSIC".into(), ..Default::default() };
    let mut kits = vec![std.clone()];
    let mut k = std.clone();
    k.name = "HOUSE".into();
    k.decay[OH] = 0.55;
    k.tune[BD] = 0.45;
    k.decay[BD] = 0.6;
    k.level[CP] = 0.85;
    kits.push(k);
    let mut k = std.clone();
    k.name = "TECHNO PUNCH".into();
    k.attack = 1.0;
    k.tune[BD] = 0.6;
    k.decay[BD] = 0.45;
    k.gain[BD] = 0.65;
    k.decay[CH] = 0.25;
    kits.push(k);
    let mut k = std.clone();
    k.name = "GABBER KICK".into();
    k.attack = 1.0;
    k.tune[BD] = 0.85;
    k.decay[BD] = 0.95;
    k.level[BD] = 1.0;
    k.gain[BD] = 1.0;
    kits.push(k);
    let mut k = std.clone();
    k.name = "GARAGE TIGHT".into();
    k.decay[BD] = 0.3;
    k.tune[SD] = 0.65;
    k.tone = 0.7;
    k.snappy = 0.6;
    k.decay[CH] = 0.2;
    kits.push(k);
    let mut k = std.clone();
    k.name = "TRANCE BIG".into();
    k.decay[BD] = 0.8;
    k.tune[BD] = 0.35;
    k.decay[OH] = 0.7;
    k.level[OH] = 0.9;
    k.snappy = 0.8;
    kits.push(k);
    let mut k = std.clone();
    k.name = "ACID DRY".into();
    k.decay = [0.3; NI];
    k.attack = 0.7;
    kits.push(k);
    let mut k = std.clone();
    k.name = "DEEP & SOFT".into();
    k.attack = 0.2;
    k.tone = 0.25;
    k.snappy = 0.35;
    k.decay[BD] = 0.7;
    k.level[RS] = 0.75;
    kits.push(k);
    for (i, k) in kits.into_iter().enumerate() {
        b.kits[i] = k;
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_daw() {
        let mut e = Engine::new(Song::default(), 48_000.0);
        let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
        // the DAW starts on beat 2 (1 quarter in): the pattern starts on step 5
        e.sync_host(Some((1.0, 120.0)));
        assert!(e.playing);
        e.render_stereo(&mut l, &mut r);
        assert_eq!(e.row_step[1], 4);
        assert_eq!(e.tempo(), 120.0);
        // a loop back to the start
        e.sync_host(Some((0.0, 120.0)));
        e.render_stereo(&mut l, &mut r);
        assert_eq!(e.row_step[1], 0);
        // the DAW stops
        e.sync_host(None);
        assert!(!e.playing);
        assert_eq!(e.tempo(), 125.0);
    }

    #[test]
    fn position_lock_can_be_switched_off() {
        let mut e = Engine::new(Song::default(), 48_000.0);
        let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
        e.sync_host(Some((1.0, 90.0)));
        assert!(e.playing);
        // switched off while the DAW plays: the pattern stops and the panel takes over
        e.song.daw_lock = false;
        e.sync_host(Some((1.1, 90.0)));
        assert!(!e.playing);
        e.start();
        e.sync_host(Some((2.0, 90.0)));
        e.render_stereo(&mut l, &mut r);
        assert!(e.playing);
        assert_eq!(e.row_step[1], 0);
        assert_eq!(e.tempo(), 125.0);
        // the DAW stopping doesn't stop it
        e.sync_host(None);
        assert!(e.playing);
        // songs saved before the option existed follow the DAW, as they always did
        let mut v = serde_json::to_value(Song::default()).unwrap();
        v.as_object_mut().unwrap().remove("daw_lock");
        assert!(serde_json::from_value::<Song>(v).unwrap().daw_lock);
    }

    #[test]
    fn sub_outputs_leave_the_mix() {
        let mut song = Song::default();
        song.sub_out[BD] = true;
        let mut e = Engine::new(song, 48_000.0);
        e.hit(BD, 1.0);
        let (mut l, mut r) = (vec![0.0f32; 2048], vec![0.0f32; 2048]);
        let (mut sl, mut sr): (Vec<Vec<f32>>, Vec<Vec<f32>>) = ((0..NI).map(|_| vec![0.0; 2048]).collect(), (0..NI).map(|_| vec![0.0; 2048]).collect());
        let mut subs: Vec<(&mut [f32], &mut [f32])> = sl.iter_mut().zip(sr.iter_mut()).map(|(a, b)| (a.as_mut_slice(), b.as_mut_slice())).collect();
        e.render(&mut l, &mut r, &mut subs);
        assert!(l.iter().all(|v| v.abs() < 1e-6));
        assert!(subs[BD].0.iter().any(|v| v.abs() > 0.01));
    }

    #[test]
    fn song_saves_small_and_reads_back() {
        let mut song = Song::default();
        song.pattern.vars[2].steps[5][7] = Step { on: true, weak: true, sub: 2, ..Default::default() };
        let text = serde_json::to_string(&song).unwrap();
        assert!(text.len() < 400_000, "saved song is {} bytes", text.len());
        let back: Song = serde_json::from_str(&text).unwrap();
        assert!(back.pattern.vars == song.pattern.vars);
        assert!(back.banks[1].patterns[3].vars == song.banks[1].patterns[3].vars);
        // a song saved by 1.0 – 1.2 (steps as objects) still opens
        let old = r#"{"steps":[[{"on":true,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0},{"on":false,"weak":false,"flam":false,"sub":0}]],"last":[16,16,16,16,16,16,16,16,16,16,16,16]}"#;
        let v: Variation = serde_json::from_str(old).unwrap();
        assert!(v.steps[0][0].on && v.steps.len() == NROWS);
    }

    #[test]
    fn classics_have_tempo() {
        let b = classics_bank();
        assert!(b.patterns.iter().filter(|p| p.tempo.is_some()).count() >= 20);
        let mut s = Song::default();
        s.take_pattern(b.patterns[9].clone());
        assert_eq!(s.tempo, 180.0);
    }
}

#[cfg(test)]
mod hw_tests {
    use super::*;

    #[test]
    fn every_measured_voice_sounds_and_stops() {
        for (hw, cir) in [(true, true), (true, false), (false, false)] {
            for i in 0..NI {
                let mut song = Song::default();
                song.hardware_voicing = hw;
                song.circuit_voicing = cir;
                let mut e = Engine::new(song, 48_000.0);
                e.hit(i, 0.94);
                let (mut l, mut r) = (vec![0.0f32; 96_000], vec![0.0f32; 96_000]);
                e.render_stereo(&mut l, &mut r);
                let peak = l.iter().chain(&r).fold(0.0f32, |m, v| m.max(v.abs()));
                assert!(peak > 0.01 && peak <= 1.0, "inst {i} hw {hw} circuit {cir}: peak {peak}");
                assert!(l[95_000..].iter().all(|v| v.abs() < 0.01), "inst {i} hw {hw} circuit {cir} still ringing");
            }
        }
    }

    /// Circuit model: the accent boost of each voice (level of the first 50 ms) against the real
    /// unit's: snare +6.1, toms +7.1, clap +5.0, rim shot +4.3 dB (knobs as recorded).
    #[test]
    fn circuit_accent_matches_the_hardware() {
        let level = |i: usize, g: f32| {
            let mut song = Song::default();
            song.kit.tune[i] = 0.5;
            song.kit.decay[i] = 1.0;
            song.kit.tone = 1.0;
            song.kit.snappy = 1.0;
            let mut e = Engine::new(song, 48_000.0);
            e.hit(i, 0.94 * g);
            let (mut l, mut r) = (vec![0.0f32; 4_800], vec![0.0f32; 4_800]);
            e.render_stereo(&mut l, &mut r);
            10.0 * (l[..2_400].iter().map(|v| v * v).sum::<f32>()).log10()
        };
        for (i, want, tol) in [(SD, 6.1, 1.0), (LT, 7.1, 1.0), (MT, 7.1, 1.0), (HT, 7.1, 1.0), (CP, 5.0, 1.0), (RS, 4.3, 1.0)] {
            let got = level(i, hw_accent_gain(1.0, i)) - level(i, 1.0);
            eprintln!("inst {i}: accent +{got:.1} dB (hardware +{want})");
            assert!((got - want).abs() < tol && got > 1.0, "inst {i}: accent {got:.1} dB, hardware {want}");
        }
    }

    /// Circuit model: no voice blows up, clips past full scale or keeps ringing, at any knob
    /// extreme, with or without accent, at 44.1 and 96 kHz.
    #[test]
    fn circuit_is_stable_everywhere() {
        for sr in [44_100.0f32, 96_000.0] {
            for i in BD..=CP {
                for k in [0.0, 1.0] {
                    for g in [1.0, hw_accent_gain(1.0, i)] {
                        let mut song = Song::default();
                        song.kit.tune[i] = k;
                        song.kit.decay[i] = k;
                        song.kit.attack = k;
                        song.kit.tone = k;
                        song.kit.snappy = k;
                        let mut e = Engine::new(song, sr);
                        e.hit(i, 0.94 * g);
                        let n = (sr * 2.5) as usize;
                        let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
                        e.render_stereo(&mut l, &mut r);
                        assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() <= 1.0), "inst {i} k {k} sr {sr}: bad sample");
                        assert!(l.iter().fold(0.0f32, |m, v| m.max(v.abs())) > 0.01, "inst {i} k {k} sr {sr}: silent");
                        assert!(l[n - (sr * 0.1) as usize..].iter().all(|v| v.abs() < 1e-3), "inst {i} k {k} sr {sr}: still ringing");
                    }
                }
            }
        }
    }

    /// Circuit model: an accented hit charges the bass drum's capacitor higher, so it is louder
    /// and rings longer (original hardware, TUNE/DECAY max: +6 dB in the first 50 ms and ~0.1 s more before -55 dB).
    #[test]
    fn circuit_accent_is_louder_and_longer() {
        let run = |g: f32| {
            let mut song = Song::default();
            song.kit.tune[BD] = 1.0;
            song.kit.decay[BD] = 1.0;
            song.kit.attack = 1.0;
            let mut e = Engine::new(song, 48_000.0);
            e.hit(BD, 0.94 * g);
            let (mut l, mut r) = (vec![0.0f32; 96_000], vec![0.0f32; 96_000]);
            e.render_stereo(&mut l, &mut r);
            let win = |a: usize| l[a..a + 1200].iter().fold(0.0f32, |m, v| m.max(v.abs()));
            let peak = win(0);
            let rms = (l[..2400].iter().map(|v| v * v).sum::<f32>() / 2400.0).sqrt();
            let end = (0..76).map(|k| k * 1200).find(|&a| win(a) < peak * 10f32.powf(-55.0 / 20.0)).unwrap_or(96_000);
            (rms, end as f32 / 48_000.0)
        };
        let (p0, t0) = run(1.0);
        let (p1, t1) = run(hw_accent_gain(1.0, BD));
        let db = 20.0 * (p1 / p0).log10();
        let longer = t1 - t0;
        eprintln!("accent: +{db:.1} dB, {longer:.3} s longer");
        assert!(db > 4.0 && db < 9.0, "accent {db} dB");
        assert!(longer > 0.03 && longer < 0.3, "accent tail {longer} s");
    }

    #[test]
    fn hardware_accent_is_about_6_db() {
        let g = hw_accent_gain(1.0, BD);
        assert!((20.0 * g.log10() - 6.7).abs() < 0.2);
        assert_eq!(hw_accent_gain(0.0, SD), 1.0);
    }
}
