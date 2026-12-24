// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! MIDI input through the ALSA sequencer, loaded at start (no build-time dependency).
//! The app shows up as a MIDI client "LINUX-9009" and connects itself to every MIDI device;
//! devices plugged in later are picked up within two seconds.

use linux9009::engine::Engine;
use libloading::Library;
use std::collections::BTreeSet;
use std::ffi::{c_char, c_int, c_uint, c_void, CString};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Seq = *mut c_void;
const CAP_READ: c_uint = 1 << 0;
const CAP_WRITE: c_uint = 1 << 1;
const CAP_SUBS_READ: c_uint = 1 << 5;
const CAP_SUBS_WRITE: c_uint = 1 << 6;
const CAP_NO_EXPORT: c_uint = 1 << 7;

pub fn start(engine: Arc<Mutex<Engine>>) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().name("midi".into()).spawn(move || unsafe {
        let Ok(lib) = Library::new("libasound.so.2") else {
            let _ = tx.send(false);
            return;
        };
        macro_rules! f {
            ($t:ty, $n:literal) => {
                match lib.get::<$t>($n) {
                    Ok(s) => *s,
                    Err(_) => {
                        let _ = tx.send(false);
                        return;
                    }
                }
            };
        }
        let seq_open = f!(unsafe extern "C" fn(*mut Seq, *const c_char, c_int, c_int) -> c_int, b"snd_seq_open\0");
        let set_name = f!(unsafe extern "C" fn(Seq, *const c_char) -> c_int, b"snd_seq_set_client_name\0");
        let create_port = f!(unsafe extern "C" fn(Seq, *const c_char, c_uint, c_uint) -> c_int, b"snd_seq_create_simple_port\0");
        let client_id = f!(unsafe extern "C" fn(Seq) -> c_int, b"snd_seq_client_id\0");
        let event_input = f!(unsafe extern "C" fn(Seq, *mut *mut u8) -> c_int, b"snd_seq_event_input\0");
        let connect_from = f!(unsafe extern "C" fn(Seq, c_int, c_int, c_int) -> c_int, b"snd_seq_connect_from\0");
        let cinfo_malloc = f!(unsafe extern "C" fn(*mut *mut c_void) -> c_int, b"snd_seq_client_info_malloc\0");
        let pinfo_malloc = f!(unsafe extern "C" fn(*mut *mut c_void) -> c_int, b"snd_seq_port_info_malloc\0");
        let cinfo_set_client = f!(unsafe extern "C" fn(*mut c_void, c_int), b"snd_seq_client_info_set_client\0");
        let cinfo_get_client = f!(unsafe extern "C" fn(*const c_void) -> c_int, b"snd_seq_client_info_get_client\0");
        let query_next_client = f!(unsafe extern "C" fn(Seq, *mut c_void) -> c_int, b"snd_seq_query_next_client\0");
        let pinfo_set_client = f!(unsafe extern "C" fn(*mut c_void, c_int), b"snd_seq_port_info_set_client\0");
        let pinfo_set_port = f!(unsafe extern "C" fn(*mut c_void, c_int), b"snd_seq_port_info_set_port\0");
        let pinfo_get_port = f!(unsafe extern "C" fn(*const c_void) -> c_int, b"snd_seq_port_info_get_port\0");
        let pinfo_get_cap = f!(unsafe extern "C" fn(*const c_void) -> c_uint, b"snd_seq_port_info_get_capability\0");
        let query_next_port = f!(unsafe extern "C" fn(Seq, *mut c_void) -> c_int, b"snd_seq_query_next_port\0");
        let nonblock = f!(unsafe extern "C" fn(Seq, c_int) -> c_int, b"snd_seq_nonblock\0");

        let mut seq: Seq = std::ptr::null_mut();
        let dflt = CString::new("default").unwrap();
        if seq_open(&mut seq, dflt.as_ptr(), 2 /* input */, 0) < 0 || seq.is_null() {
            let _ = tx.send(false);
            return;
        }
        nonblock(seq, 1);
        let name = CString::new("LINUX-9009").unwrap();
        set_name(seq, name.as_ptr());
        let pname = CString::new("MIDI In").unwrap();
        let port = create_port(seq, pname.as_ptr(), CAP_WRITE | CAP_SUBS_WRITE, (1 << 1) | (1 << 20));
        if port < 0 {
            let _ = tx.send(false);
            return;
        }
        let me = client_id(seq);
        let _ = tx.send(true);
        let mut cinfo: *mut c_void = std::ptr::null_mut();
        let mut pinfo: *mut c_void = std::ptr::null_mut();
        cinfo_malloc(&mut cinfo);
        pinfo_malloc(&mut pinfo);
        let mut connected: BTreeSet<(c_int, c_int)> = BTreeSet::new();
        let mut last_scan = Instant::now() - Duration::from_secs(10);
        loop {
            if last_scan.elapsed() > Duration::from_secs(2) {
                last_scan = Instant::now();
                cinfo_set_client(cinfo, -1);
                while query_next_client(seq, cinfo) >= 0 {
                    let c = cinfo_get_client(cinfo);
                    if c == me || c == 0 || c == 14 {
                        continue;
                    }
                    pinfo_set_client(pinfo, c);
                    pinfo_set_port(pinfo, -1);
                    while query_next_port(seq, pinfo) >= 0 {
                        let cap = pinfo_get_cap(pinfo);
                        let p = pinfo_get_port(pinfo);
                        if cap & (CAP_READ | CAP_SUBS_READ) == (CAP_READ | CAP_SUBS_READ) && cap & CAP_NO_EXPORT == 0 && !connected.contains(&(c, p)) {
                            if connect_from(seq, port, c, p) >= 0 {
                                connected.insert((c, p));
                            }
                        }
                    }
                }
            }
            let mut got = false;
            loop {
                let mut ev: *mut u8 = std::ptr::null_mut();
                let r = event_input(seq, &mut ev);
                if r < 0 || ev.is_null() {
                    break;
                }
                got = true;
                let ty = *ev;
                match ty {
                    6 => {
                        // note on: channel, note, velocity at 16, 17, 18
                        let note = *ev.add(17);
                        let vel = *ev.add(18);
                        if vel > 0 {
                            if let Ok(mut e) = engine.lock() {
                                e.midi_note(note, vel);
                            }
                        }
                    }
                    10 => {
                        let param = u32::from_ne_bytes([*ev.add(20), *ev.add(21), *ev.add(22), *ev.add(23)]);
                        let value = i32::from_ne_bytes([*ev.add(24), *ev.add(25), *ev.add(26), *ev.add(27)]);
                        if let Ok(mut e) = engine.lock() {
                            e.midi_cc(param.min(127) as u8, value.clamp(0, 127) as u8);
                        }
                    }
                    _ => {}
                }
            }
            if !got {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    });
    rx.recv_timeout(Duration::from_secs(3)).unwrap_or(false)
}
