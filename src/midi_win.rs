// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! MIDI input for the stand-alone app on Windows (winmm). It listens to every device.
//! Devices plugged in later are picked up within two seconds.

use linux9009::engine::Engine;
use std::ffi::c_void;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[repr(C)]
struct InCaps {
    maker: u16,
    product: u16,
    version: u32,
    name: [u16; 32],
    support: u32,
}

#[link(name = "winmm")]
extern "system" {
    fn midiInGetNumDevs() -> u32;
    fn midiInGetDevCapsW(id: usize, caps: *mut InCaps, size: u32) -> u32;
    fn midiInOpen(h: *mut *mut c_void, id: u32, callback: usize, user: usize, flags: u32) -> u32;
    fn midiInStart(h: *mut c_void) -> u32;
    fn midiInReset(h: *mut c_void) -> u32;
    fn midiInClose(h: *mut c_void) -> u32;
}

const CALLBACK_FUNCTION: u32 = 0x0003_0000;
const MIM_DATA: u32 = 0x3C3;

/// Windows calls this on its own thread, where hardly anything is allowed: pass the message on.
unsafe extern "system" fn received(_h: *mut c_void, msg: u32, user: usize, data: usize, _time: usize) {
    if msg == MIM_DATA {
        let _ = (*(user as *const Sender<u32>)).send(data as u32);
    }
}

/// An open device, closed when dropped. Windows holds a pointer to the sender, so it is boxed and goes last.
struct Input {
    handle: *mut c_void,
    _to: Box<Sender<u32>>,
}

impl Input {
    fn open(id: u32, to: Sender<u32>) -> Option<Self> {
        let to = Box::new(to);
        let mut handle = std::ptr::null_mut();
        unsafe {
            if midiInOpen(&mut handle, id, received as *const () as usize, &*to as *const Sender<u32> as usize, CALLBACK_FUNCTION) != 0 {
                return None;
            }
            midiInStart(handle);
        }
        Some(Self { handle, _to: to })
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        unsafe {
            midiInReset(self.handle);
            midiInClose(self.handle);
        }
    }
}

fn devices() -> Vec<String> {
    (0..unsafe { midiInGetNumDevs() })
        .map(|id| {
            let mut c = InCaps { maker: 0, product: 0, version: 0, name: [0; 32], support: 0 };
            unsafe { midiInGetDevCapsW(id as usize, &mut c, std::mem::size_of::<InCaps>() as u32) };
            let n = c.name.iter().position(|&x| x == 0).unwrap_or(32);
            String::from_utf16_lossy(&c.name[..n])
        })
        .collect()
}

/// Start the MIDI thread.
pub fn start(engine: Arc<Mutex<Engine>>) -> bool {
    std::thread::Builder::new()
        .name("midi".into())
        .spawn(move || {
            let (tx, rx) = channel::<u32>();
            let mut open: Vec<Input> = Vec::new();
            let mut known: Option<(Vec<String>, String)> = None;
            let mut refused = false;
            let mut last_scan: Option<Instant> = None;
            loop {
                let choice = String::new();
                if last_scan.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) || known.as_ref().is_some_and(|k| k.1 != choice) {
                    last_scan = Some(Instant::now());
                    let names = devices();
                    let now = (names, choice);
                    // a device another program is using is refused: try it again each time
                    if refused || known.as_ref() != Some(&now) {
                        open.clear();
                        refused = false;
                        for (id, name) in now.0.iter().enumerate() {
                            if now.1.is_empty() || *name == now.1 {
                                match Input::open(id as u32, tx.clone()) {
                                    Some(i) => open.push(i),
                                    None => refused = true,
                                }
                            }
                        }
                        known = Some(now);
                    }
                }
                let m = match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(m) => m.to_le_bytes(),
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                let (a, b) = (m[1] & 0x7F, m[2] & 0x7F);
                if let Ok(mut e) = engine.lock() {
                    match m[0] & 0xF0 {
                        0x90 if b > 0 => e.midi_note(a, b),
                        0xB0 => e.midi_cc(a, b),
                        _ => {}
                    }
                }
            }
        })
        .is_ok()
}
