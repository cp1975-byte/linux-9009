// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! Sound output for Windows: WASAPI in shared mode, on the default output device. It follows the default
//! device when that changes, and comes back by itself when a device is unplugged.

use linux9009::engine::Engine;

use std::ffi::c_void;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const RATE: u32 = 48_000;
const BLOCK: usize = 128;
/// Sound kept ready ahead, in 100 ns units: 30 ms.
const BUFFER: i64 = 300_000;

type Hr = i32;
type Obj = *mut *const usize;

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

#[repr(C, packed)]
struct WaveFormat {
    tag: u16,
    channels: u16,
    rate: u32,
    bytes_per_sec: u32,
    block_align: u16,
    bits: u16,
    extra: u16,
}

const MM_ENUMERATOR: Guid = Guid(0xBCDE_0395, 0xE52F, 0x467C, [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E]);
const IID_ENUMERATOR: Guid = Guid(0xA956_64D2, 0x9614, 0x4F35, [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6]);
const IID_AUDIO_CLIENT: Guid = Guid(0x1CB9_AD4C, 0xDBFA, 0x4C32, [0xB1, 0x78, 0xC2, 0xF5, 0x68, 0xA7, 0x03, 0xB2]);
const IID_RENDER_CLIENT: Guid = Guid(0xF294_ACFC, 0x3146, 0x4483, [0xA7, 0xBF, 0xAD, 0xDC, 0xA7, 0xC2, 0x60, 0xE2]);

const CLSCTX_ALL: u32 = 23;
/// Wake by event; let Windows convert the rate and the number of channels, with its good converter.
const FLAGS: u32 = 0x0004_0000 | 0x8000_0000 | 0x0800_0000;

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, model: u32) -> Hr;
    fn CoCreateInstance(class: *const Guid, outer: *mut c_void, ctx: u32, iid: *const Guid, out: *mut Obj) -> Hr;
    fn CoTaskMemFree(p: *mut c_void);
}
#[link(name = "kernel32")]
extern "system" {
    fn CreateEventW(attr: *mut c_void, manual: i32, initial: i32, name: *const u16) -> *mut c_void;
    fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
    fn CloseHandle(h: *mut c_void) -> i32;
}
#[link(name = "avrt")]
extern "system" {
    fn AvSetMmThreadCharacteristicsW(task: *const u16, index: *mut u32) -> *mut c_void;
}

/// Call method number `$n` of a COM object.
macro_rules! com {
    ($o:expr, $n:literal, ($($t:ty),*) $(, $a:expr)*) => {{
        let f: unsafe extern "system" fn(Obj $(, $t)*) -> Hr = std::mem::transmute(*(*$o).add($n));
        f($o $(, $a)*)
    }};
}

/// A COM object, released when dropped.
struct Com(Obj);
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            com!(self.0, 2, ());
        }
    }
}

struct Event(*mut c_void);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// The default output device and its name inside Windows.
unsafe fn default_device(list: &Com) -> Option<(Com, Vec<u16>)> {
    let mut dev: Obj = std::ptr::null_mut();
    if com!(list.0, 4, (i32, i32, *mut Obj), 0, 0, &mut dev) < 0 || dev.is_null() {
        return None;
    }
    let dev = Com(dev);
    let mut id: *mut u16 = std::ptr::null_mut();
    if com!(dev.0, 5, (*mut *mut u16), &mut id) < 0 || id.is_null() {
        return None;
    }
    let mut n = 0;
    while *id.add(n) != 0 {
        n += 1;
    }
    let name = std::slice::from_raw_parts(id, n).to_vec();
    CoTaskMemFree(id as *mut c_void);
    Some((dev, name))
}

// The order matters: the render client goes before the audio client.
struct Output {
    render: Com,
    client: Com,
    event: Event,
    size: u32,
    device: Vec<u16>,
    checked: Instant,
}

impl Output {
    unsafe fn open(list: &Com, rate: u32) -> Option<Self> {
        let (dev, device) = default_device(list)?;
        let mut o: Obj = std::ptr::null_mut();
        if com!(dev.0, 3, (*const Guid, u32, *mut c_void, *mut Obj), &IID_AUDIO_CLIENT, CLSCTX_ALL, std::ptr::null_mut(), &mut o) < 0 {
            return None;
        }
        let client = Com(o);
        let format = WaveFormat { tag: 3 /* float */, channels: 2, rate, bytes_per_sec: rate * 8, block_align: 8, bits: 32, extra: 0 };
        if com!(client.0, 3, (i32, u32, i64, i64, *const WaveFormat, *const Guid), 0, FLAGS, BUFFER, 0, &format, std::ptr::null()) < 0 {
            return None;
        }
        let mut size = 0u32;
        if com!(client.0, 4, (*mut u32), &mut size) < 0 {
            return None;
        }
        let event = Event(CreateEventW(std::ptr::null_mut(), 0, 0, std::ptr::null()));
        if com!(client.0, 13, (*mut c_void), event.0) < 0 {
            return None;
        }
        let mut o: Obj = std::ptr::null_mut();
        if com!(client.0, 14, (*const Guid, *mut Obj), &IID_RENDER_CLIENT, &mut o) < 0 {
            return None;
        }
        let render = Com(o);
        if com!(client.0, 10, ()) < 0 {
            return None;
        }
        Some(Self { render, client, event, size, device, checked: Instant::now() })
    }

    /// Fill the free part of the buffer. False when the device is gone or is no longer the default one.
    unsafe fn play(&mut self, list: &Com, mut fill: impl FnMut(&mut [f32])) -> bool {
        WaitForSingleObject(self.event.0, 100);
        let mut queued = 0u32;
        if com!(self.client.0, 6, (*mut u32), &mut queued) < 0 {
            return false;
        }
        let free = self.size.saturating_sub(queued);
        if free > 0 {
            let mut p: *mut f32 = std::ptr::null_mut();
            if com!(self.render.0, 3, (u32, *mut *mut f32), free, &mut p) < 0 || p.is_null() {
                return false;
            }
            fill(std::slice::from_raw_parts_mut(p, free as usize * 2));
            if com!(self.render.0, 4, (u32, u32), free, 0) < 0 {
                return false;
            }
        }
        if self.checked.elapsed() > Duration::from_secs(1) {
            self.checked = Instant::now();
            return default_device(list).is_some_and(|(_, name)| name == self.device);
        }
        true
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        unsafe {
            com!(self.client.0, 11, ());
        }
    }
}

/// Start the sound thread. Returns the name of the sound system in use, or None.
pub fn start(engine: Arc<Mutex<Engine>>) -> Option<&'static str> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("sound".into())
        .spawn(move || unsafe {
            CoInitializeEx(std::ptr::null_mut(), 0);
            let task: Vec<u16> = "Pro Audio\0".encode_utf16().collect();
            AvSetMmThreadCharacteristicsW(task.as_ptr(), &mut 0);
            let mut o: Obj = std::ptr::null_mut();
            if CoCreateInstance(&MM_ENUMERATOR, std::ptr::null_mut(), CLSCTX_ALL, &IID_ENUMERATOR, &mut o) < 0 {
                let _ = tx.send(None);
                return;
            }
            let list = Com(o);
            let (mut l, mut r) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
            loop {
                let rate = RATE;
                let Some(mut out) = Output::open(&list, rate) else {
                    // no device, or it went away: try again until there is one
                    let _ = tx.send(None);
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                };
                if let Ok(mut e) = engine.lock() {
                    e.set_sample_rate(rate as f32);
                }
                let _ = tx.send(Some("Windows (WASAPI)"));
                loop {
                    let alive = out.play(&list, |buf| {
                        for chunk in buf.chunks_mut(BLOCK * 2) {
                            let n = chunk.len() / 2;
                            if let Ok(mut e) = engine.lock() {
                                e.render_stereo(&mut l[..n], &mut r[..n]);
                            }
                            for (i, s) in chunk.chunks_exact_mut(2).enumerate() {
                                s[0] = l[i].clamp(-1.0, 1.0) * 0.977;
                                s[1] = r[i].clamp(-1.0, 1.0) * 0.977;
                            }
                        }
                    });
                    if !alive {
                        break;
                    }
                }
            }
        })
        .ok()?;
    rx.recv_timeout(Duration::from_secs(3)).ok().flatten()
}
