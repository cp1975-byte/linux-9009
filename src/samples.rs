// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! The hi-hats and cymbals of the original machine are 6-bit PCM samples in ROM. Here they play from
//! the free "Rhythm Composer Samples" set by Rob Roy Recordings (1995), built in and kept unchanged
//! in assets/rob-roy-909 together with its TR909SET.TXT (free to copy and distribute unmodified, not
//! for profit). Positions 0, 2, 4, 6, 8 and 10 of the DECAY (hats) or TUNE (cymbals) knob were recorded.
//!
//! You can play other recordings instead: put WAV files in `~/.local/share/linux9009/hat-samples/`
//! (or `$XDG_DATA_HOME/linux9009/hat-samples/`; on Windows `%LOCALAPPDATA%\linux9009\hat-samples`), six per sound for knob positions 0, 20 … 100 %:
//! `ch-0.wav` … `ch-5.wav`, `oh-…`, `crash-…`, `ride-…`, or a set with the 1995 file names
//! (`hhcd0` … `hhcda`, `hhod…`, `cshd…`, `rided…`, any case, loose or in subfolders).
//! Without the `rob-roy-samples` feature and without such a folder, the hats and cymbals are
//! synthesised. Everything is read once, when the first engine starts (never on the audio thread).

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
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("linux9009").join("hat-samples"));
    }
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
        let mut set = built_in();
        // your own recordings replace the built-in ones, sound by sound
        if let Some(d) = folder().filter(|d| d.is_dir()) {
            let f = index(&d);
            let mut rate = set.rate;
            let mine = [six(&f, "ch", "hhcd", &mut rate), six(&f, "oh", "hhod", &mut rate), six(&f, "crash", "cshd", &mut rate), six(&f, "ride", "rided", &mut rate)];
            if mine.iter().any(|v| !v[0].is_empty()) {
                let [ch, oh, cc, rc] = mine;
                let pick = |m: Vec<Vec<f32>>, b: Vec<Vec<f32>>| if m[0].is_empty() { b } else { m };
                set = Set { ch: pick(ch, set.ch), oh: pick(oh, set.oh), cc: pick(cc, set.cc), rc: pick(rc, set.rc), rate };
            }
        }
        set
    })
}

#[cfg(feature = "rob-roy-samples")]
macro_rules! six_in {
    ($p:literal) => {
        [
            include_bytes!(concat!("../assets/rob-roy-909/", $p, "0.WAV")).as_slice(),
            include_bytes!(concat!("../assets/rob-roy-909/", $p, "2.WAV")).as_slice(),
            include_bytes!(concat!("../assets/rob-roy-909/", $p, "4.WAV")).as_slice(),
            include_bytes!(concat!("../assets/rob-roy-909/", $p, "6.WAV")).as_slice(),
            include_bytes!(concat!("../assets/rob-roy-909/", $p, "8.WAV")).as_slice(),
            include_bytes!(concat!("../assets/rob-roy-909/", $p, "A.WAV")).as_slice(),
        ]
    };
}

/// The built-in Rob Roy set (the `rob-roy-samples` feature, on by default).
#[cfg(feature = "rob-roy-samples")]
fn built_in() -> Set {
    let mut rate = 44_100.0;
    let mut load = |files: [&[u8]; 6]| {
        files
            .iter()
            .map(|f| match parse_wav(f) {
                Some((x, r)) => {
                    rate = r;
                    x
                }
                None => Vec::new(),
            })
            .collect::<Vec<_>>()
    };
    let (ch, oh, cc, rc) = (load(six_in!("HHCD")), load(six_in!("HHOD")), load(six_in!("CSHD")), load(six_in!("RIDED")));
    Set { ch, oh, cc, rc, rate }
}

/// A build of GPL code only: no recordings, the hats and cymbals are synthesised.
#[cfg(not(feature = "rob-roy-samples"))]
fn built_in() -> Set {
    let none = || vec![Vec::new(); 6];
    Set { ch: none(), oh: none(), cc: none(), rc: none(), rate: 44_100.0 }
}
