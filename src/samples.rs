// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-909, a 909-style rhythm composer. Copyright (C) 2026 cp1975-byte and contributors.

//! The hi-hats and cymbals of the original machine are 6-bit PCM samples in ROM. Here they
//! play from the free "Roland TR-909 Rhythm Composer Samples" set by Rob Roy Recordings (1995),
//! kept unchanged in assets/rob-roy-909 together with its TR909SET.TXT (free to copy and
//! distribute unmodified, not for profit). Positions 0, 2, 4, 6, 8 and 10 of the DECAY (hats)
//! or TUNE (cymbals) knob were recorded.

use std::sync::OnceLock;

pub const SAMPLE_RATE: f32 = 44_100.0;

pub struct Set {
    pub ch: Vec<Vec<f32>>,
    pub oh: Vec<Vec<f32>>,
    pub cc: Vec<Vec<f32>>,
    pub rc: Vec<Vec<f32>>,
}

#[cfg(feature = "rob-roy-samples")]
macro_rules! six {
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

#[cfg_attr(not(feature = "rob-roy-samples"), allow(dead_code))]
/// Read a PCM WAV (8 or 16 bit, mono or stereo → mono) into floats.
fn parse_wav(b: &[u8]) -> Vec<f32> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Vec::new();
    }
    let mut pos = 12;
    let mut channels = 1usize;
    let mut bits = 16u16;
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let len = u32::from_le_bytes([b[pos + 4], b[pos + 5], b[pos + 6], b[pos + 7]]) as usize;
        let body = pos + 8;
        let end = (body + len).min(b.len());
        if id == b"fmt " && end - body >= 16 {
            channels = u16::from_le_bytes([b[body + 2], b[body + 3]]).max(1) as usize;
            bits = u16::from_le_bytes([b[body + 14], b[body + 15]]);
        } else if id == b"data" {
            let d = &b[body..end];
            let mut out = Vec::new();
            match bits {
                8 => {
                    for f in d.chunks(channels) {
                        out.push(f.iter().map(|&x| (x as f32 - 128.0) / 128.0).sum::<f32>() / channels as f32);
                    }
                }
                _ => {
                    for f in d.chunks(2 * channels) {
                        let mut s = 0.0;
                        for c in f.chunks(2) {
                            if c.len() == 2 {
                                s += i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0;
                            }
                        }
                        out.push(s / channels as f32);
                    }
                }
            }
            return out;
        }
        pos = body + len + (len & 1);
    }
    Vec::new()
}

/// The sample set, built in with the `rob-roy-samples` feature (on by default).
#[cfg(feature = "rob-roy-samples")]
pub fn get() -> &'static Set {
    static SET: OnceLock<Set> = OnceLock::new();
    SET.get_or_init(|| {
        let load = |files: [&[u8]; 6]| files.iter().map(|f| parse_wav(f)).collect::<Vec<_>>();
        Set { ch: load(six!("HHCD")), oh: load(six!("HHOD")), cc: load(six!("CSHD")), rc: load(six!("RIDED")) }
    })
}

/// Without the `rob-roy-samples` feature the set is empty and the hi-hats and cymbals are
/// synthesised (metallic oscillators through 6-bit PCM, see synth.rs): a build made only of GPL code.
#[cfg(not(feature = "rob-roy-samples"))]
pub fn get() -> &'static Set {
    static SET: OnceLock<Set> = OnceLock::new();
    SET.get_or_init(|| {
        let none = || vec![Vec::new(); 6];
        Set { ch: none(), oh: none(), cc: none(), rc: none() }
    })
}
