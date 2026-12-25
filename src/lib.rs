// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! LINUX-9009 as a VST3 / CLAP instrument plug-in. The stand-alone app (src/main.rs) uses the same
//! engine, sounds and panel.

pub mod circuit;
pub mod engine;
pub mod hw_tables;
pub mod samples;
pub mod synth;
pub mod tools;
pub mod ui;

use engine::{Engine, Song, NI};
use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, resizable_window::ResizableWindow, EguiState};
use std::sync::{Arc, Mutex};

/// Keeps the banks, the pattern and the kit inside the DAW project.
pub struct SongStore(Arc<Mutex<Engine>>);

impl<'a> PersistentField<'a, Song> for SongStore {
    fn set(&self, new_value: Song) {
        if let Ok(mut e) = self.0.lock() {
            e.song = new_value;
        }
    }
    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&Song) -> R,
    {
        let e = self.0.lock().unwrap();
        f(&e.song)
    }
}

#[derive(Params)]
pub struct Linux9009Params {
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,
    #[persist = "song"]
    song: SongStore,
}

pub struct Linux9009 {
    params: Arc<Linux9009Params>,
    engine: Arc<Mutex<Engine>>,
}

impl Default for Linux9009 {
    fn default() -> Self {
        let engine = Arc::new(Mutex::new(Engine::new(Song::default(), 48_000.0)));
        Self {
            params: Arc::new(Linux9009Params { editor_state: EguiState::from_size(1200, 525), song: SongStore(engine.clone()) }),
            engine,
        }
    }
}

const SUB_NAMES: [&str; NI] = [
    "Sub 1 Bass Drum",
    "Sub 2 Snare Drum",
    "Sub 3 Low Tom",
    "Sub 4 Mid Tom",
    "Sub 5 Hi Tom",
    "Sub 6 Rim Shot",
    "Sub 7 Hand Clap",
    "Sub 8 Closed Hihat",
    "Sub 9 Open Hihat",
    "Sub 10 Crash",
    "Sub 11 Ride",
];

impl Plugin for Linux9009 {
    const NAME: &'static str = "LINUX-9009";
    const VENDOR: &'static str = "Craft Anything";
    const URL: &'static str = "https://github.com/cp1975-byte/linux-9009";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    // First layout: main mix + 11 stereo sub outputs (SUB OUTPUT window). Second: main mix only.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: NonZeroU32::new(2),
            aux_output_ports: &[new_nonzero_u32(2); NI],
            names: PortNames { layout: Some("Multi-out"), main_input: None, main_output: Some("Main Out (Mix)"), aux_inputs: &[], aux_outputs: &SUB_NAMES },
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: NonZeroU32::new(2),
            names: PortNames { layout: Some("Stereo"), main_input: None, main_output: Some("Main Out (Mix)"), aux_inputs: &[], aux_outputs: &[] },
            ..AudioIOLayout::const_default()
        },
    ];

    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let engine = self.engine.clone();
        let state = self.params.editor_state.clone();
        create_egui_editor(
            self.params.editor_state.clone(),
            ui::View::default(),
            |ctx, _| {
                ctx.set_visuals(nih_plug_egui::egui::Visuals::dark());
                ui::install_fonts(ctx);
            },
            move |ctx, _setter, view| {
                ResizableWindow::new("linux9009").min_size([600.0, 240.0]).show(ctx, state.as_ref(), |ui| {
                    let info = ui::DrawInfo { sound: None, midi: true, plugin: true };
                    ui::draw_in(ui, &engine, view, &info);
                });
            },
        )
    }

    fn initialize(&mut self, _layout: &AudioIOLayout, config: &BufferConfig, _context: &mut impl InitContext<Self>) -> bool {
        if let Ok(mut e) = self.engine.lock() {
            e.set_sample_rate(config.sample_rate);
        }
        true
    }

    fn process(&mut self, buffer: &mut Buffer, aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let t = context.transport();
        let host = if t.playing { t.pos_beats().zip(t.tempo) } else { None };
        let n = buffer.samples();
        let out = buffer.as_slice();
        let (left, rest) = out.split_at_mut(1);
        let left = &mut *left[0];
        let right = &mut *rest[0];

        let mut e = match self.engine.lock() {
            Ok(e) => e,
            Err(_) => return ProcessStatus::Normal,
        };
        e.sync_host(host);

        let mut pos = 0usize;
        let mut next = context.next_event();
        while pos < n {
            while let Some(ev) = next {
                if (ev.timing() as usize) > pos {
                    break;
                }
                match ev {
                    NoteEvent::NoteOn { note, velocity, .. } => e.midi_note(note, (velocity * 127.0).round().clamp(1.0, 127.0) as u8),
                    NoteEvent::MidiCC { cc, value, .. } => e.midi_cc(cc, (value.clamp(0.0, 1.0) * 127.0).round() as u8),
                    _ => {}
                }
                next = context.next_event();
            }
            let end = match next {
                Some(ev) => (ev.timing() as usize).clamp(pos + 1, n),
                None => n,
            };
            let multi = aux.outputs.len() >= NI && aux.outputs.iter().all(|b| b.channels() >= 2 && b.samples() >= end);
            if multi {
                let mut it = aux.outputs.iter_mut();
                let mut subs: [(&mut [f32], &mut [f32]); NI] = std::array::from_fn(|_| {
                    let b = it.next().unwrap();
                    let ch = b.as_slice();
                    let (l, r) = ch.split_at_mut(1);
                    (&mut l[0][pos..end], &mut r[0][pos..end])
                });
                e.render(&mut left[pos..end], &mut right[pos..end], &mut subs);
            } else {
                e.render(&mut left[pos..end], &mut right[pos..end], &mut []);
            }
            pos = end;
        }
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for Linux9009 {
    const CLAP_ID: &'static str = "com.craft-anything.linux909";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("analogue-style drum machine");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::Instrument, ClapFeature::DrumMachine, ClapFeature::Synthesizer, ClapFeature::Stereo];
}

impl Vst3Plugin for Linux9009 {
    const VST3_CLASS_ID: [u8; 16] = *b"Linux909RhythmCm";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Instrument, Vst3SubCategory::Drum];
}

nih_export_clap!(Linux9009);
nih_export_vst3!(Linux9009);
