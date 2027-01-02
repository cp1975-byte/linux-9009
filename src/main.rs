// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! LINUX-9009 rhythm composer: stand-alone drum machine.

// no console window next to the app on Windows
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg_attr(windows, path = "audio_win.rs")]
mod audio;
#[cfg_attr(windows, path = "midi_win.rs")]
mod midi;

use linux9009::{engine, ui};

use eframe::egui;
use engine::{Engine, Song};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn save_path() -> PathBuf {
    if let (true, Some(dir)) = (cfg!(windows), std::env::var_os("APPDATA")) {
        return PathBuf::from(dir).join("LINUX-9009").join("state.json");
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    // before 2.0 the app was called LINUX-909 and kept its state in ~/.config/linux909
    let new = base.join("linux9009").join("state.json");
    let old = base.join("linux909").join("state.json");
    if !new.exists() && old.exists() {
        old
    } else {
        new
    }
}

fn load_song() -> Option<Song> {
    serde_json::from_str(&std::fs::read_to_string(save_path()).ok()?).ok()
}

fn save_song(song: &Song) {
    let p = save_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string(song) {
        let _ = std::fs::write(p, text);
    }
}

struct App {
    engine: Arc<Mutex<Engine>>,
    view: ui::View,
    sound: Option<&'static str>,
    midi: bool,
    screenshot: Option<PathBuf>,
    frame: u32,
    shot_requested: bool,
    last_save: f64,
}

impl App {
    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else { return };
        ctx.request_repaint();
        self.frame += 1;
        if self.frame >= 120 && !self.shot_requested {
            self.shot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = shot {
            let [w, h] = img.size;
            let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                if let Err(e) = buf.save(&path) {
                    eprintln!("could not save the picture: {e}");
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.frame > 1500 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_screenshot(ctx);
        let info = ui::DrawInfo { sound: self.sound, midi: self.midi, plugin: false };
        ui::draw(ctx, &self.engine, &mut self.view, &info);
        // save the work every 30 s as well as on exit
        let now = ctx.input(|i| i.time);
        if self.screenshot.is_none() && now - self.last_save > 30.0 {
            self.last_save = now;
            if let Ok(e) = self.engine.lock() {
                save_song(&e.song);
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.screenshot.is_none() {
            if let Ok(e) = self.engine.lock() {
                save_song(&e.song);
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let flag = |f: &str| args.iter().any(|a| a == f);
    let screenshot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let open_edit = flag("--edit");
    let play = flag("--play");

    // --render-voice <wav> <inst 0-10> <tune> <decay> <attack> <tone> <snappy> [velocity]: one dry hit,
    // mono, 44.1 kHz, level full, for comparing with recordings of the original hardware.
    if let Some(i) = args.iter().position(|a| a == "--render-voice") {
        let v: Vec<f32> = args[i + 2..].iter().take(7).filter_map(|a| a.parse().ok()).collect();
        let sr = 44_100usize;
        let mut song = Song::default();
        // LINUX9009_MODEL=measured / plugin picks another voice model (default: circuit)
        match std::env::var("LINUX9009_MODEL").as_deref() {
            Ok("measured") => song.circuit_voicing = false,
            Ok("plugin") => song.hardware_voicing = false,
            _ => {}
        }
        let inst = v[0] as usize;
        song.kit.tune[inst] = v[1];
        song.kit.decay[inst] = v[2];
        song.kit.attack = v[3];
        song.kit.tone = v[4];
        song.kit.snappy = v[5];
        song.kit.level[inst] = 1.0;
        song.kit.pan = [0.5; engine::NI];
        let mut e = Engine::new(song, sr as f32);
        // LINUX9009_ACCENT=<0..1>: an accented hit at that TOTAL ACCENT instead of a MIDI note
        match std::env::var("LINUX9009_ACCENT").ok().and_then(|a| a.parse::<f32>().ok()) {
            Some(a) => e.hit(inst, 0.94 * engine::hw_accent_gain(a, inst)),
            None => e.midi_note([36u8, 38, 43, 47, 50, 37, 39, 42, 46, 49, 51][inst], v.get(6).copied().unwrap_or(100.0) as u8),
        }
        let n = sr * 3 / 2;
        let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
        e.render_stereo(&mut l, &mut r);
        let mono: Vec<f32> = l.iter().zip(&r).map(|(a, b)| (a + b) * 0.5).collect();
        std::fs::write(&args[i + 1], linux9009::tools::wav_bytes(&mono, &mono, sr as u32)).expect("write the WAV");
        return Ok(());
    }

    // --render-hits <wav>: one hit of each instrument (BD SD LT MT HT RS CP CH OH CC RC), 2 s apart
    // from 1 s, MIDI velocity 100, 48 kHz, default kit, no window. Same timing as tools/calibration-hits.mid,
    // so it can be compared with a recording of the original.
    if let Some(path) = args.iter().position(|a| a == "--render-hits").and_then(|i| args.get(i + 1)) {
        let sr = 48_000usize;
        let mut song = Song::default();
        song.kit = engine::Kit::default();
        // pans centred, like the calibration recordings of the original
        song.kit.pan = [0.5; engine::NI];
        // --knobs <0..1>: set every TUNE / DECAY / ATTACK / TONE / SNAPPY knob (calibration)
        if let Some(v) = args.iter().position(|a| a == "--knobs").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f32>().ok()) {
            song.kit.tune = [v; engine::NI];
            song.kit.decay = [v; engine::NI];
            song.kit.attack = v;
            song.kit.tone = v;
            song.kit.snappy = v;
        }
        let mut e = Engine::new(song, sr as f32);
        let notes = [36u8, 38, 43, 47, 50, 37, 39, 42, 46, 49, 51];
        let total = sr * (3 + 2 * notes.len());
        let (mut l, mut r) = (vec![0.0f32; total], vec![0.0f32; total]);
        let mut pos = 0;
        for (i, &n) in notes.iter().enumerate() {
            let at = sr * (1 + 2 * i);
            e.render_stereo(&mut l[pos..at], &mut r[pos..at]);
            e.midi_note(n, 100);
            pos = at;
        }
        e.render_stereo(&mut l[pos..], &mut r[pos..]);
        let mut wav = Vec::with_capacity(44 + total * 4);
        let data_len = (total * 4) as u32;
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_len).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&(sr as u32).to_le_bytes());
        wav.extend_from_slice(&(sr as u32 * 4).to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        for i in 0..total {
            for v in [l[i], r[i]] {
                wav.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32_000.0) as i16).to_le_bytes());
            }
        }
        std::fs::write(path, wav).expect("write the WAV");
        return Ok(());
    }

    // A check run starts from the built-in content and never touches saved work.
    let mut song = if screenshot.is_some() { Song::default() } else { load_song().unwrap_or_default() };
    song.add_missing_banks();
    if flag("--compact") {
        song.compact = true;
    }
    if flag("--original") {
        song.compact = false;
    }
    let compact = song.compact;
    let engine = Arc::new(Mutex::new(Engine::new(song, audio::RATE as f32)));
    let sound = if screenshot.is_some() && !play { None } else { audio::start(engine.clone()) };
    let midi = if screenshot.is_some() { false } else { midi::start(engine.clone()) };
    if play {
        if let Ok(mut e) = engine.lock() {
            e.start();
        }
    }

    let scale = 0.75;
    let h = ui::canvas_height(compact, open_edit);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("LINUX-9009 drum machine")
        .with_app_id("linux9009")
        .with_inner_size([ui::W * scale, h * scale])
        .with_min_inner_size([640.0, 260.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../packaging/linux9009.png")) {
        viewport = viewport.with_icon(icon);
    }
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    if screenshot.is_some() {
        // A Wayland compositor stops sending frames to a window it isn't showing (another
        // window on top, a locked screen), and the picture would never come. Through X11
        // (XWayland) the window keeps drawing; and no waiting for vsync either.
        if std::env::var_os("DISPLAY").is_some() {
            std::env::remove_var("WAYLAND_DISPLAY");
        }
        options.vsync = false;
    }
    let open_list = flag("--list");
    let open_option = flag("--option");
    let open_win = if flag("--help-window") { Some(ui::Overlay::Help) } else if flag("--about") { Some(ui::Overlay::About) } else if flag("--subout") { Some(ui::Overlay::SubOut) } else if flag("--setup") { Some(ui::Overlay::Setup) } else { None };
    let open_gp = flag("--panel");
    eframe::run_native(
        "LINUX-9009",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            ui::install_fonts(&cc.egui_ctx);
            let mut view = ui::View::default();
            view.edit_open = open_edit;
            view.panel_gp = open_gp;
            if open_list {
                view.overlay = ui::Overlay::List;
            } else if open_option {
                view.overlay = ui::Overlay::Option;
            } else if let Some(w) = open_win {
                view.overlay = w;
            }
            Ok(Box::new(App { engine, view, sound, midi, screenshot, frame: 0, shot_requested: false, last_save: 0.0 }))
        }),
    )
}
