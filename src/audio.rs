// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! Sound output for Linux. The system sound library is loaded when the program starts
//! (PulseAudio / PipeWire first, then ALSA), so nothing extra is needed to build it.

use linux9009::engine::Engine;
use libloading::{Library, Symbol};
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CString};
use std::sync::{Arc, Mutex};

const BLOCK: usize = 256;
pub const RATE: u32 = 48_000;

trait Sink: Send {
    fn write(&mut self, data: &[i16]) -> bool;
}

#[repr(C)]
struct PaSampleSpec {
    format: c_int,
    rate: u32,
    channels: u8,
}

#[repr(C)]
struct PaBufferAttr {
    maxlength: u32,
    tlength: u32,
    prebuf: u32,
    minreq: u32,
    fragsize: u32,
}

type PaNew = unsafe extern "C" fn(*const c_char, *const c_char, c_int, *const c_char, *const c_char, *const PaSampleSpec, *const c_void, *const PaBufferAttr, *mut c_int) -> *mut c_void;
type PaWrite = unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;

struct Pulse {
    _lib: Library,
    handle: *mut c_void,
    write: PaWrite,
}
unsafe impl Send for Pulse {}

impl Pulse {
    fn open(rate: u32) -> Option<Self> {
        unsafe {
            let lib = Library::new("libpulse-simple.so.0").ok()?;
            let new: Symbol<PaNew> = lib.get(b"pa_simple_new\0").ok()?;
            let write = *lib.get::<PaWrite>(b"pa_simple_write\0").ok()?;
            let spec = PaSampleSpec { format: 3, rate, channels: 2 };
            let bytes = (rate / 33) * 4;
            let attr = PaBufferAttr { maxlength: u32::MAX, tlength: bytes, prebuf: u32::MAX, minreq: u32::MAX, fragsize: u32::MAX };
            let app = CString::new("LINUX-9009").unwrap();
            let stream = CString::new("Rhythm composer").unwrap();
            let mut err: c_int = 0;
            let handle = new(std::ptr::null(), app.as_ptr(), 1, std::ptr::null(), stream.as_ptr(), &spec, std::ptr::null(), &attr, &mut err);
            if handle.is_null() {
                return None;
            }
            Some(Self { _lib: lib, handle, write })
        }
    }
}

impl Sink for Pulse {
    fn write(&mut self, data: &[i16]) -> bool {
        let mut err = 0;
        unsafe { (self.write)(self.handle, data.as_ptr() as *const c_void, data.len() * 2, &mut err) >= 0 }
    }
}

type SndOpen = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
type SndSetParams = unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
type SndWritei = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
type SndRecover = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;

struct Alsa {
    _lib: Library,
    pcm: *mut c_void,
    writei: SndWritei,
    recover: SndRecover,
}
unsafe impl Send for Alsa {}

impl Alsa {
    fn open(rate: u32) -> Option<Self> {
        unsafe {
            let lib = Library::new("libasound.so.2").ok()?;
            let open: Symbol<SndOpen> = lib.get(b"snd_pcm_open\0").ok()?;
            let set: Symbol<SndSetParams> = lib.get(b"snd_pcm_set_params\0").ok()?;
            let writei = *lib.get::<SndWritei>(b"snd_pcm_writei\0").ok()?;
            let recover = *lib.get::<SndRecover>(b"snd_pcm_recover\0").ok()?;
            let name = CString::new("default").unwrap();
            let mut pcm: *mut c_void = std::ptr::null_mut();
            if open(&mut pcm, name.as_ptr(), 0, 0) < 0 || pcm.is_null() {
                return None;
            }
            if set(pcm, 2, 3, 2, rate as c_uint, 1, 30_000) < 0 {
                return None;
            }
            Some(Self { _lib: lib, pcm, writei, recover })
        }
    }
}

impl Sink for Alsa {
    fn write(&mut self, data: &[i16]) -> bool {
        let mut frames = data.len() / 2;
        let mut off = 0;
        while frames > 0 {
            let n = unsafe { (self.writei)(self.pcm, data[off..].as_ptr() as *const c_void, frames as c_ulong) };
            if n < 0 {
                if unsafe { (self.recover)(self.pcm, n as c_int, 1) } < 0 {
                    return false;
                }
                continue;
            }
            frames -= n as usize;
            off += n as usize * 2;
        }
        true
    }
}

/// Start the sound thread. Returns the name of the sound system in use, or None.
pub fn start(engine: Arc<Mutex<Engine>>) -> Option<&'static str> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("sound".into())
        .spawn(move || {
            let opened: Option<(Box<dyn Sink>, &'static str)> = if let Some(p) = Pulse::open(RATE) {
                Some((Box::new(p), "PulseAudio / PipeWire"))
            } else {
                Alsa::open(RATE).map(|a| (Box::new(a) as Box<dyn Sink>, "ALSA"))
            };
            let Some((mut sink, name)) = opened else {
                let _ = tx.send(None);
                return;
            };
            let _ = tx.send(Some(name));
            let mut l = vec![0.0f32; BLOCK];
            let mut r = vec![0.0f32; BLOCK];
            let mut pcm = vec![0i16; BLOCK * 2];
            loop {
                if let Ok(mut e) = engine.lock() {
                    e.render_stereo(&mut l, &mut r);
                }
                for i in 0..BLOCK {
                    pcm[2 * i] = (l[i].clamp(-1.0, 1.0) * 32_000.0) as i16;
                    pcm[2 * i + 1] = (r[i].clamp(-1.0, 1.0) * 32_000.0) as i16;
                }
                if !sink.write(&pcm) {
                    break;
                }
            }
        })
        .ok()?;
    rx.recv_timeout(std::time::Duration::from_secs(3)).ok().flatten()
}
