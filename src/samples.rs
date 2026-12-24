// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! Optional hi-hat and cymbal recordings that you supply yourself.
//!
//! LINUX-9009 ships no recordings: out of the box the hi-hats and cymbals are synthesised (metallic
//! oscillators through a 6-bit converter, see synth.rs). If you have a set of hi-hat and cymbal
//! recordings that you are allowed to use, put the WAV files in
//! `~/.local/share/linux9009/hat-samples/` (or `$XDG_DATA_HOME/linux9009/hat-samples/`), six per sound for
//! knob positions 0, 20, 40, 60, 80 and 100 %:
//!
//! - closed hat `ch-0.wav` … `ch-5.wav` (DECAY)
//! - open hat `oh-0.wav` … `oh-5.wav` (DECAY)
//! - crash `crash-0.wav` … `crash-5.wav` (TUNE)
//! - ride `ride-0.wav` … `ride-5.wav` (TUNE)
//!
//! A set with the 1995 "hhcd0 … hhcda / hhod / cshd / rided" file names is read as well, as it
//! comes (any case, files loose or in subfolders): just unpack it into that folder.
//! The files are read once, when the first engine starts (never on the audio thread).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

pub struct Set {
    pub ch: Vec<Vec<f32>>,
    pub oh: Vec<Vec<f32>>,
    pub cc: Vec<Vec<f32>>,
    pub rc: Vec<Vec<f32>>,
    /// sample rate of the recordings
    pub rate: f32,
}

/// Read a PCM WAV (8, 16 or 24 bit, mono or stereo → mono) into floats, with its sample rate.
fn parse_wav(b: &[u8]) -> Option<(Vec<f32>, f32)> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12;
    let (mut channels, mut bits, mut rate) = (1usize, 16u16, 44_100u32);
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let len = u32::from_le_bytes([b[pos + 4], b[pos + 5], b[pos + 6], b[pos + 7]]) as usize;
        let body = pos + 8;
        let end = (body + len).min(b.len());
        if id == b"fmt " && end - body >= 16 {
            channels = u16::from_le_bytes([b[body + 2], b[body + 3]]).max(1) as usize;
            rate = u32::from_le_bytes([b[body + 4], b[body + 5], b[body + 6], b[body + 7]]);
            bits = u16::from_le_bytes([b[body + 14], b[body + 15]]);
        } else if id == b"data" {
            let w = (bits as usize / 8).max(1);
            let out = b[body..end]
                .chunks_exact(w * channels)
                .map(|f| {
                    f.chunks_exact(w)
                        .map(|c| match w {
                            1 => (c[0] as f32 - 128.0) / 128.0,
                            2 => i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0,
                            _ => i32::from_le_bytes([0, c[w - 3], c[w - 2], c[w - 1]]) as f32 / 2_147_483_648.0,
                        })
                        .sum::<f32>()
                        / channels as f32
                })
                .collect();
            return Some((out, rate as f32));
        }
        pos = body + len + (len & 1);
    }
    None
}

/// Where you can put your own hi-hat and cymbal recordings.
pub fn folder() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .map(|d| d.join("linux9009").join("hat-samples"))
}

/// Every WAV file in the folder and up to two levels of subfolders, by lower-case name (so a set
/// unpacked as-is works, whatever the case of its names or its folder layout).
fn index(dir: &PathBuf) -> HashMap<String, PathBuf> {
    fn walk(d: &std::path::Path, depth: u32, out: &mut HashMap<String, PathBuf>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name.starts_with('.') || name == "__macosx" {
                continue;
            }
            if p.is_dir() {
                if depth < 2 {
                    walk(&p, depth + 1, out);
                }
            } else if name.ends_with(".wav") {
                out.entry(name).or_insert(p);
            }
        }
    }
    let mut out = HashMap::new();
    walk(dir, 0, &mut out);
    out
}

/// Six recordings of one sound, or six empty ones if any is missing.
fn six(files: &HashMap<String, PathBuf>, name: &str, old: &str, rate: &mut f32) -> Vec<Vec<f32>> {
    let mut out = Vec::new();
    for (k, o) in "02468a".chars().enumerate() {
        let tries = [format!("{name}-{k}.wav"), format!("{old}{o}.wav")];
        match tries.iter().filter_map(|n| files.get(n)).find_map(|p| std::fs::read(p).ok()).and_then(|b| parse_wav(&b)) {
            Some((x, r)) => {
                *rate = r;
                out.push(x);
            }
            None => return vec![Vec::new(); 6],
        }
    }
    out
}

/// The recordings, read once; empty (synthesised hats and cymbals) when there are none.
pub fn get() -> &'static Set {
    static SET: OnceLock<Set> = OnceLock::new();
    SET.get_or_init(|| {
        let mut rate = 44_100.0;
        match folder().filter(|d| d.is_dir()) {
            Some(d) => {
                let f = index(&d);
                Set {
                    ch: six(&f, "ch", "hhcd", &mut rate),
                    oh: six(&f, "oh", "hhod", &mut rate),
                    cc: six(&f, "crash", "cshd", &mut rate),
                    rc: six(&f, "ride", "rided", &mut rate),
                    rate,
                }
            }
            None => {
                let none = || vec![Vec::new(); 6];
                Set { ch: none(), oh: none(), cc: none(), rc: none(), rate }
            }
        }
    })
}
