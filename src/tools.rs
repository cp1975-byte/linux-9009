// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! File tools from the original's OPTION menu, adapted to a stand-alone app:
//! "Drag & Drop Pattern as MIDI / Audio" become exports of the shown variation to files,
//! "Sub Output" sends chosen instruments to their own audio files, and
//! "Import / Export Bank TSV" read and write a bank as a tab-separated text file.

use crate::engine::*;
use std::path::PathBuf;

/// The person's own folder: $HOME, or %USERPROFILE% on Windows (where HOME, if set at all, belongs
/// to some other tool).
pub fn user_folder() -> PathBuf {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

pub fn exports_folder() -> PathBuf {
    user_folder().join("LINUX-9009 Exports")
}

fn safe(name: &str) -> String {
    name.trim().chars().map(|c| if c.is_alphanumeric() || c == '-' || c == ' ' { c } else { '_' }).collect::<String>().trim().replace(' ', "_")
}

/// General-MIDI style notes, as the original receives them.
pub const NOTES: [u8; NI] = [36, 38, 43, 47, 50, 37, 39, 42, 46, 49, 51];

fn vlq(mut n: u32, out: &mut Vec<u8>) {
    let mut b = vec![(n & 0x7f) as u8];
    n >>= 7;
    while n > 0 {
        b.insert(0, ((n & 0x7f) as u8) | 0x80);
        n >>= 7;
    }
    out.extend(b);
}

/// One pass through a variation as a MIDI file (channel 10).
pub fn variation_midi(song: &Song, var: usize) -> Vec<u8> {
    let ppq: u32 = 960;
    let pat = &song.pattern;
    let v = &pat.vars[var];
    let spq = SCALE_PER_QUARTER[pat.scale as usize % 4];
    let step_ticks = ppq as f64 / spq;
    let steps = v.last.iter().copied().max().unwrap_or(16) as usize;
    let mut ev: Vec<(u32, [u8; 3])> = Vec::new();
    for t in 0..steps {
        let acc_step = t % v.last[0].max(1) as usize;
        let acc = v.steps[0][acc_step].on;
        for i in 0..NI {
            let s = t % v.last[i + 1].max(1) as usize;
            let st = v.steps[i + 1][s];
            if !st.on {
                continue;
            }
            let mut vel: f32 = if st.weak { 64.0 } else { 100.0 };
            if acc {
                vel += 27.0 * (0.4 + 0.6 * song.kit.accent);
            }
            let mut start = t as f64 * step_ticks;
            if s % 2 == 1 {
                start += step_ticks * 0.5 * (song.shuffle * pat.shuffle[i]) as f64;
            }
            let mut hits = vec![(start, vel)];
            if st.sub > 0 {
                let n = st.sub as usize + 1;
                hits = (0..n).map(|k| (start + step_ticks * k as f64 / n as f64, if k == 0 { vel } else { vel * 0.85 })).collect();
            } else if st.flam {
                let gap = flam_ms(pat.flam_type) / 1000.0 * song.tempo as f64 / 60.0 * ppq as f64;
                hits = vec![(start, vel * 0.6), (start + gap, vel)];
            }
            for (at, v) in hits {
                let at = at.round() as u32;
                let v = (v.round() as u8).clamp(1, 127);
                ev.push((at, [0x99, NOTES[i], v]));
                ev.push((at + (step_ticks * 0.5) as u32, [0x89, NOTES[i], 0]));
            }
        }
    }
    ev.sort_by_key(|e| (e.0, e.1[0] == 0x99));
    let mut trk = Vec::new();
    let us = (60_000_000.0 / song.tempo as f64).round() as u32;
    trk.extend([0x00, 0xFF, 0x51, 0x03, (us >> 16) as u8, (us >> 8) as u8, us as u8]);
    let name = format!("{} {}", pat.name, (b'A' + var as u8) as char);
    trk.extend([0x00, 0xFF, 0x03, name.len().min(127) as u8]);
    trk.extend(name.bytes().take(127));
    let mut last = 0;
    for (t, m) in ev {
        vlq(t - last, &mut trk);
        trk.extend(m);
        last = t;
    }
    let end = (steps as f64 * step_ticks).round() as u32;
    vlq(end.saturating_sub(last), &mut trk);
    trk.extend([0xFF, 0x2F, 0x00]);
    let mut out = b"MThd".to_vec();
    out.extend(6u32.to_be_bytes());
    out.extend(0u16.to_be_bytes());
    out.extend(1u16.to_be_bytes());
    out.extend((ppq as u16).to_be_bytes());
    out.extend(b"MTrk");
    out.extend((trk.len() as u32).to_be_bytes());
    out.extend(trk);
    out
}

pub fn wav_bytes(l: &[f32], r: &[f32], sr: u32) -> Vec<u8> {
    let n = l.len();
    let data_len = (n * 4) as u32;
    let mut w = Vec::with_capacity(44 + n * 4);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data_len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&sr.to_le_bytes());
    w.extend_from_slice(&(sr * 4).to_le_bytes());
    w.extend_from_slice(&4u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..n {
        for v in [l[i], r[i]] {
            w.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32_000.0) as i16).to_le_bytes());
        }
    }
    w
}

/// Play a variation offline (one pass + 2 s for the sounds to ring out). `only` limits it to
/// some instruments (the others are muted).
pub fn render_variation(song: &Song, var: usize, only: Option<&[usize]>) -> (Vec<f32>, Vec<f32>) {
    let sr = 48_000.0f32;
    let mut e = Engine::new(song.clone(), sr);
    if let Some(list) = only {
        for i in 0..NI {
            e.mute[i] = !list.contains(&i);
        }
    } else {
        for i in 0..NI {
            e.mute[i] = song.sub_out[i];
        }
    }
    e.play_vars = vec![var];
    e.cur_var = var;
    let pat = &song.pattern;
    let steps = pat.vars[var].last.iter().copied().max().unwrap_or(16) as f64;
    let spq = SCALE_PER_QUARTER[pat.scale as usize % 4];
    let len = (steps * 60.0 / song.tempo as f64 / spq * sr as f64) as usize;
    let tail = (2.0 * sr) as usize;
    let (mut l, mut r) = (vec![0.0f32; len + tail + 64], vec![0.0f32; len + tail + 64]);
    e.start();
    e.render_stereo(&mut l[..len + 64], &mut r[..len + 64]);
    e.stop();
    e.render_stereo(&mut l[len + 64..], &mut r[len + 64..]);
    (l, r)
}

/// Export the shown variation; returns a message for the display.
pub fn export_variation(song: &Song, var: usize, audio: bool) -> Result<String, String> {
    let dir = exports_folder();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let base = format!("{}_{}", safe(&song.pattern.name), (b'A' + var as u8) as char);
    if !audio {
        let p = dir.join(format!("{base}.mid"));
        std::fs::write(&p, variation_midi(song, var)).map_err(|e| e.to_string())?;
        return Ok(format!("Saved {}", p.display()));
    }
    let (l, r) = render_variation(song, var, None);
    let p = dir.join(format!("{base}.wav"));
    std::fs::write(&p, wav_bytes(&l, &r, 48_000)).map_err(|e| e.to_string())?;
    let mut n = 1;
    for i in 0..NI {
        if song.sub_out[i] {
            let (l, r) = render_variation(song, var, Some(&[i]));
            std::fs::write(dir.join(format!("{base}_{}.wav", SHORT_NAMES[i])), wav_bytes(&l, &r, 48_000)).map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    Ok(format!("Saved {n} file(s) in {}", dir.display()))
}

// ---------------- bank as TSV ----------------

pub(crate) fn step_char(s: &Step) -> char {
    if !s.on {
        return '.';
    }
    match (s.weak, s.flam, s.sub) {
        (false, false, 0) => 'x',
        (true, false, 0) => 'w',
        (false, true, 0) => 'f',
        (true, true, 0) => 'F',
        (false, _, n) => (b'1' + n) as char,
        (true, _, n) => (b'a' + n - 1) as char,
    }
}

pub(crate) fn char_step(c: char) -> Step {
    match c {
        'x' => Step { on: true, ..Default::default() },
        'w' => Step { on: true, weak: true, ..Default::default() },
        'f' => Step { on: true, flam: true, ..Default::default() },
        'F' => Step { on: true, weak: true, flam: true, ..Default::default() },
        '2' | '3' | '4' => Step { on: true, sub: c as u8 - b'1', ..Default::default() },
        'a' | 'b' | 'c' => Step { on: true, weak: true, sub: c as u8 - b'a' + 1, ..Default::default() },
        _ => Step::default(),
    }
}

const ROW_NAMES: [&str; NROWS] = ["AC", "BD", "SD", "LT", "MT", "HT", "RS", "CP", "CH", "OH", "CC", "RC"];

fn list(v: &[f32]) -> String {
    v.iter().map(|x| format!("{x:.3}")).collect::<Vec<_>>().join(",")
}

fn parse_list(s: &str, out: &mut [f32]) {
    for (o, v) in out.iter_mut().zip(s.split(',')) {
        if let Ok(x) = v.trim().parse::<f32>() {
            *o = x.clamp(0.0, 1.0);
        }
    }
}

pub fn bank_to_tsv(b: &Bank) -> String {
    let mut t = String::new();
    t.push_str(&format!("LINUX-9009 BANK\t{}\n", b.name));
    let empty = Pattern::default();
    for (slot, p) in b.patterns.iter().enumerate() {
        if p.name == empty.name && p.vars.iter().all(|v| v.is_empty()) {
            continue;
        }
        let mut extra = String::new();
        if let Some(t) = p.tempo {
            extra.push_str(&format!("\tTEMPO={t}"));
        }
        if let Some(sw) = p.swing {
            extra.push_str(&format!("\tSWING={sw}"));
        }
        t.push_str(&format!("PATTERN\t{}\t{}\tSCALE={}\tFLAM={}\tSUBSTEP={}\tSHUFFLE={}{}\n", slot + 1, p.name, p.scale, p.flam_type + 1, p.sub_type, list(&p.shuffle), extra));
        for (vi, v) in p.vars.iter().enumerate() {
            if v.is_empty() && v.last == [16; NROWS] {
                continue;
            }
            for r in 0..NROWS {
                let steps: String = v.steps[r].iter().map(step_char).collect();
                t.push_str(&format!("STEP\t{}\t{}\tLAST={}\t{}\n", (b'A' + vi as u8) as char, ROW_NAMES[r], v.last[r], steps));
            }
        }
    }
    for (slot, k) in b.kits.iter().enumerate() {
        if k.name == "INIT KIT" {
            continue;
        }
        t.push_str(&format!(
            "KIT\t{}\t{}\tACCENT={:.3}\tATTACK={:.3}\tTONE={:.3}\tSNAPPY={:.3}\tTUNE={}\tLEVEL={}\tDECAY={}\tGAIN={}\tPAN={}\n",
            slot + 1,
            k.name,
            k.accent,
            k.attack,
            k.tone,
            k.snappy,
            list(&k.tune),
            list(&k.level),
            list(&k.decay),
            list(&k.gain),
            list(&k.pan)
        ));
    }
    t
}

pub fn bank_from_tsv(text: &str) -> Option<Bank> {
    let mut lines = text.lines();
    let first = lines.next()?;
    // banks saved before 2.0 (when LINUX-9009 was called LINUX-909) start with the old name
    let name = first.strip_prefix("LINUX-9009 BANK\t").or_else(|| first.strip_prefix("LINUX-909 BANK\t"))?.trim().to_string();
    let mut b = Bank::empty(&name);
    let mut cur: Option<usize> = None;
    for line in lines {
        let f: Vec<&str> = line.split('\t').collect();
        match f.first().copied() {
            Some("PATTERN") if f.len() >= 3 => {
                let slot = f[1].parse::<usize>().ok()?.clamp(1, NSLOTS) - 1;
                let p = &mut b.patterns[slot];
                p.name = f[2].chars().take(16).collect();
                for kv in &f[3..] {
                    if let Some((k, v)) = kv.split_once('=') {
                        match k {
                            "SCALE" => p.scale = v.parse::<u8>().unwrap_or(0) % 4,
                            "FLAM" => p.flam_type = v.parse::<u8>().unwrap_or(5).clamp(1, 9) - 1,
                            "SUBSTEP" => p.sub_type = v.parse::<u8>().unwrap_or(1).clamp(1, 3),
                            "SHUFFLE" => parse_list(v, &mut p.shuffle),
                            "TEMPO" => p.tempo = v.parse::<f32>().ok(),
                            "SWING" => p.swing = v.parse::<f32>().ok(),
                            _ => {}
                        }
                    }
                }
                cur = Some(slot);
            }
            Some("STEP") if f.len() >= 5 => {
                let slot = cur?;
                let vi = (f[1].bytes().next()?.wrapping_sub(b'A')) as usize;
                let r = ROW_NAMES.iter().position(|n| *n == f[2])?;
                if vi < 8 {
                    let v = &mut b.patterns[slot].vars[vi];
                    if let Some(l) = f[3].strip_prefix("LAST=") {
                        v.last[r] = l.parse::<u8>().unwrap_or(16).clamp(1, 16);
                    }
                    for (i, c) in f[4].chars().take(16).enumerate() {
                        v.steps[r][i] = char_step(c);
                    }
                }
            }
            Some("KIT") if f.len() >= 3 => {
                let slot = f[1].parse::<usize>().ok()?.clamp(1, NSLOTS) - 1;
                let k = &mut b.kits[slot];
                k.name = f[2].chars().take(16).collect();
                for kv in &f[3..] {
                    if let Some((key, v)) = kv.split_once('=') {
                        let one = || v.parse::<f32>().unwrap_or(0.5).clamp(0.0, 1.0);
                        match key {
                            "ACCENT" => k.accent = one(),
                            "ATTACK" => k.attack = one(),
                            "TONE" => k.tone = one(),
                            "SNAPPY" => k.snappy = one(),
                            "TUNE" => parse_list(v, &mut k.tune),
                            "LEVEL" => parse_list(v, &mut k.level),
                            "DECAY" => parse_list(v, &mut k.decay),
                            "GAIN" => parse_list(v, &mut k.gain),
                            "PAN" => parse_list(v, &mut k.pan),
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Some(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tsv_round_trip() {
        let mut b = classics_bank();
        b.patterns[3].vars[2].steps[5][7] = Step { on: true, weak: true, sub: 2, ..Default::default() };
        b.patterns[3].vars[2].last[4] = 12;
        let t = bank_to_tsv(&b);
        let back = bank_from_tsv(&t).expect("parse");
        assert_eq!(back.name, b.name);
        for i in 0..NSLOTS {
            assert_eq!(back.patterns[i].name, b.patterns[i].name);
            assert!(back.patterns[i].vars == b.patterns[i].vars, "pattern {i}");
            assert_eq!(back.patterns[i].tempo, b.patterns[i].tempo);
            assert_eq!(back.kits[i].name, b.kits[i].name);
        }
    }

    #[test]
    fn midi_is_valid() {
        let song = Song::default();
        let m = variation_midi(&song, 0);
        assert_eq!(&m[0..4], b"MThd");
        assert!(m.windows(4).any(|w| w == b"MTrk"));
        assert!(m.len() > 60);
    }
}
