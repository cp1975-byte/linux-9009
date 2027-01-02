// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

//! The panel, drawn on a 1600-wide canvas that is scaled to the window (drag the window
//! corner to zoom, like the original).

use crate::engine::*;
use crate::synth::*;
use eframe::egui::{self, epaint::Mesh, Align2, Color32, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use std::path::PathBuf;

pub const W: f32 = 1600.0;
pub const H_ORIGINAL: f32 = 940.0;
pub const H_COMPACT: f32 = 596.0;
pub const H_EDIT: f32 = 1170.0;

const BG_TOP: Color32 = Color32::from_rgb(208, 215, 223);
const BG_BOT: Color32 = Color32::from_rgb(192, 200, 210);
const SLATE: Color32 = Color32::from_rgb(34, 48, 68);
const ORANGE: Color32 = Color32::from_rgb(0, 156, 166);
const ORANGE_BOX: Color32 = Color32::from_rgb(0, 138, 150);
const INK: Color32 = Color32::from_rgb(28, 30, 30);
const LCD: Color32 = Color32::from_rgb(64, 0, 0);
const LCD_TEXT: Color32 = Color32::from_rgb(255, 64, 40);
const KNOB_PTR: Color32 = Color32::from_rgb(30, 196, 206);

/// Edit window rows from top to bottom, as in the original (its "ptnStepInst" table).
const EDIT_ORDER: [usize; NROWS] = [0, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1];
const EDIT_NAMES: [&str; NROWS] = ["ACCENT", "RIDE", "CRASH", "OPEN HH", "CLOSED HH", "HAND CLAP", "RIM SHOT", "HIGH TOM", "MID TOM", "LOW TOM", "SNARE DRUM", "BASS DRUM"];

const STEP_X: [f32; 16] = [266., 347., 431., 512., 596., 677., 761., 842., 926., 1007., 1091., 1172., 1256., 1337., 1421., 1502.];

#[derive(PartialEq, Clone, Copy)]
pub enum Overlay {
    None,
    List,
    Option,
    Help,
    About,
    SubOut,
    Setup,
}

pub struct View {
    pub edit_open: bool,
    pub panel_gp: bool,
    pub sel_row: usize,
    pub edit_var: usize,
    pub follow: bool,
    pub weak_mode: bool,
    pub flam_mode: bool,
    pub sub_mode: bool,
    pub last_mode: bool,
    pub overlay: Overlay,
    list_open: bool,
    list_kit: bool,
    list_sel: usize,
    rename: String,
    bank_rename: String,
    clip_var: Option<Variation>,
    clip_row: Option<[Step; 16]>,
    message: Option<(String, f64)>,
    last_h: f32,
    last_scale: f32,
    zoom_until: f64,
    pub status: Option<String>,
    opt_anchor: Pos2,
    tsv_files: Vec<PathBuf>,
    load_files: Vec<PathBuf>,
}

impl Default for View {
    fn default() -> Self {
        View {
            edit_open: false,
            panel_gp: false,
            sel_row: 1,
            edit_var: 0,
            follow: false,
            weak_mode: false,
            flam_mode: false,
            sub_mode: false,
            last_mode: false,
            overlay: Overlay::None,
            list_open: false,
            list_kit: false,
            list_sel: 0,
            rename: String::new(),
            bank_rename: String::new(),
            clip_var: None,
            clip_row: None,
            message: None,
            last_h: 0.0,
            last_scale: 0.0,
            zoom_until: 0.0,
            status: None,
            opt_anchor: Pos2::ZERO,
            tsv_files: Vec::new(),
            load_files: Vec::new(),
        }
    }
}

pub fn canvas_height(compact: bool, edit: bool) -> f32 {
    if edit {
        H_EDIT
    } else if compact {
        H_COMPACT
    } else {
        H_ORIGINAL
    }
}

pub fn banks_folder() -> PathBuf {
    let home = crate::tools::user_folder();
    // before 2.0 the banks folder was called "LINUX-909 Banks"
    let (new, old) = (home.join("LINUX-9009 Banks"), home.join("LINUX-909 Banks"));
    if !new.exists() && old.exists() {
        old
    } else {
        new
    }
}

#[derive(Clone, Copy)]
struct Cv {
    o: Pos2,
    s: f32,
}

impl Cv {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(self.o.x + x * self.s, self.o.y + y * self.s)
    }
    fn r(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(self.p(x0, y0), self.p(x1, y1))
    }
    fn rc(&self, cx: f32, cy: f32, w: f32, h: f32) -> Rect {
        self.r(cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0)
    }
    fn f(&self, size: f32) -> FontId {
        FontId::proportional((size * self.s).max(4.0))
    }
    /// the bold face (Liberation Sans Bold, bundled)
    fn b(&self, size: f32) -> FontId {
        FontId::new((size * self.s).max(4.0), egui::FontFamily::Name("bold".into()))
    }
    fn m(&self, size: f32) -> FontId {
        FontId::monospace((size * self.s).max(4.0))
    }
}

/// Load the bundled bold face once per egui context (stand-alone window or plug-in window).
pub fn install_fonts(ctx: &egui::Context) {
    let id = Id::new("linux9009_fonts");
    if ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) {
        return;
    }
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("liberation-bold".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/LiberationSans-Bold.ttf"))));
    let mut fam = vec!["liberation-bold".to_string()];
    fam.extend(fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(egui::FontFamily::Name("bold".into()), fam);
    ctx.set_fonts(fonts);
    ctx.data_mut(|d| d.insert_temp(id, true));
}

/// Smoothly follow `target` (for hover glows and knob movement).
fn ease(ui: &Ui, id: Id, target: f32, secs: f32) -> f32 {
    ui.ctx().animate_value_with_time(id, target, secs)
}

/// How much the pointer is over `rect`, eased in and out (0..1).
fn hover_amt(ui: &Ui, rect: Rect) -> f32 {
    let id = Id::new(("hover", (rect.min.x * 4.0) as i32, (rect.min.y * 4.0) as i32));
    let on = ui.rect_contains_pointer(rect);
    ui.ctx().animate_bool_with_time(id, on, 0.12)
}

/// A rounded vertical gradient (many thin bands, clipped by the rounding at the ends).
fn round_grad(ui: &Ui, rect: Rect, rad: f32, top: Color32, bot: Color32) {
    let p = ui.painter();
    p.rect_filled(rect, rad, bot);
    let inner = Rect::from_min_max(Pos2::new(rect.min.x, rect.min.y + rad), Pos2::new(rect.max.x, rect.max.y - rad));
    if inner.height() > 0.0 {
        vgrad(ui, inner, top, bot);
    }
    p.rect_filled(Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.min.y + rad * 2.0)), egui::CornerRadius { nw: rad as u8, ne: rad as u8, sw: 0, se: 0 }, top);
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

fn vgrad(ui: &Ui, rect: Rect, top: Color32, bot: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bot);
    mesh.colored_vertex(rect.left_bottom(), bot);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(mesh));
}

fn hgrad(ui: &Ui, rect: Rect, left: Color32, right: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(mesh));
}

fn text(ui: &Ui, cv: Cv, x: f32, y: f32, s: &str, size: f32, color: Color32, align: Align2) {
    ui.painter().text(cv.p(x, y), align, s, cv.f(size), color);
}

fn bold(ui: &Ui, cv: Cv, x: f32, y: f32, s: &str, size: f32, color: Color32, align: Align2) {
    ui.painter().text(cv.p(x, y), align, s, cv.b(size * 0.92), color);
}

/// Very heavy text (for the model name).
fn heavy(ui: &Ui, cv: Cv, x: f32, y: f32, s: &str, size: f32, color: Color32, align: Align2) {
    ui.painter().text(cv.p(x, y), align, s, cv.b(size), color);
}

/// Wide, spaced capitals (for "DRUM MACHINE").
fn spaced(ui: &Ui, cv: Cv, x_right: f32, y: f32, s: &str, size: f32, spacing: f32, color: Color32) {
    let chars: Vec<char> = s.chars().collect();
    let total = chars.len() as f32 * spacing;
    let mut x = x_right - total;
    for c in chars {
        if c != ' ' {
            let st = c.to_string();
            ui.painter().text(cv.p(x + spacing / 2.0, y), Align2::CENTER_CENTER, &st, cv.b(size * 0.86), color);
        }
        x += spacing;
    }
}

/// A soft drop shadow: layered, growing, fading rounded rectangles.
fn shadow(ui: &Ui, rect: Rect, s: f32) {
    let p = ui.painter();
    for k in 0..6 {
        let g = k as f32 * 0.9 * s;
        p.rect_filled(rect.translate(Vec2::new(0.4 * s, 2.2 * s)).expand(g), 4.0 * s + g, Color32::from_black_alpha(16 - 2 * k as u8));
    }
}

/// A black panel button; `lit` paints its face in a colour instead.
fn black_button(ui: &Ui, cv: Cv, rect: Rect, lit: Option<Color32>, pressed: bool) {
    let s = cv.s;
    if !pressed {
        shadow(ui, rect, s);
    }
    let r = if pressed { rect.translate(Vec2::new(0.0, 1.5 * s)) } else { rect };
    let hov = hover_amt(ui, rect);
    let rad = (4.0 * s).min(r.height() * 0.3);
    match lit {
        None => {
            let lift = (hov * 22.0) as u8;
            round_grad(ui, r, rad, Color32::from_rgb(52 + lift, 54 + lift, 58 + lift), Color32::from_rgb(12, 12, 14));
            ui.painter().rect_stroke(r, rad, Stroke::new(1.0 * s, Color32::from_rgb(6, 6, 8)), StrokeKind::Inside);
            ui.painter().line_segment([r.left_top() + Vec2::new(rad, 1.4 * s), r.right_top() + Vec2::new(-rad, 1.4 * s)], Stroke::new(1.0 * s, Color32::from_white_alpha(28 + lift)));
        }
        Some(c) => {
            let hi = Color32::from_rgb(c.r().saturating_add(70), c.g().saturating_add(60), c.b().saturating_add(60));
            for k in 1..=3 {
                ui.painter().rect_filled(r.expand(k as f32 * 2.0 * s), rad + k as f32 * 2.0 * s, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 22));
            }
            round_grad(ui, r, rad, hi, c);
            ui.painter().rect_stroke(r, rad, Stroke::new(1.0 * s, Color32::from_black_alpha(120)), StrokeKind::Inside);
        }
    }
}

fn lcd(ui: &Ui, cv: Cv, rect: Rect) {
    let s = cv.s;
    let rad = 3.0 * s;
    round_grad(ui, rect, rad, Color32::from_rgb(70, 8, 10), Color32::from_rgb(36, 0, 2));
    // glass: a faint sheen on the upper half
    let top = Rect::from_min_max(rect.min + Vec2::new(rad, 1.5 * s), Pos2::new(rect.max.x - rad, rect.center().y));
    vgrad(ui, top, Color32::from_white_alpha(16), Color32::from_white_alpha(0));
    ui.painter().rect_stroke(rect, rad, Stroke::new(1.2 * s, Color32::from_rgb(14, 0, 0)), StrokeKind::Inside);
}

fn orange_label(ui: &Ui, cv: Cv, x0: f32, y0: f32, x1: f32, y1: f32) {
    ui.painter().rect_filled(cv.r(x0, y0, x1, y1), 3.0 * cv.s, ORANGE_BOX);
}

fn note_glyph(ui: &Ui, cv: Cv, x: f32, y: f32, size: f32, eighth: bool) {
    let c = Color32::from_rgb(228, 228, 222);
    let s = cv.s;
    ui.painter().circle_filled(cv.p(x, y), size * 0.32 * s, c);
    ui.painter().line_segment([cv.p(x + size * 0.28, y), cv.p(x + size * 0.28, y - size)], Stroke::new(1.3 * s, c));
    if eighth {
        ui.painter().line_segment([cv.p(x + size * 0.28, y - size), cv.p(x + size * 0.75, y - size * 0.45)], Stroke::new(1.3 * s, c));
    }
}

fn param_label(p: P) -> String {
    match p {
        P::Accent => "TOTAL ACCENT".into(),
        P::Volume => "VOLUME".into(),
        P::Shuffle => "SHUFFLE".into(),
        P::Tune(i) => format!("{} TUNE", SHORT_NAMES[i]),
        P::Level(i) => format!("{} LEVEL", SHORT_NAMES[i]),
        P::Decay(i) => format!("{} DECAY", SHORT_NAMES[i]),
        P::Attack => "BD ATTACK".into(),
        P::Tone => "SD TONE".into(),
        P::Snappy => "SD SNAPPY".into(),
        P::Gain(i) => format!("{} GAIN", SHORT_NAMES[i]),
        P::Pan(i) => format!("{} PAN", SHORT_NAMES[i]),
    }
}

fn knob(ui: &Ui, cv: Cv, e: &mut Engine, cx: f32, cy: f32, r: f32, p: P, ticks: usize) {
    let s = cv.s;
    let rect = cv.rc(cx, cy, r * 2.3, r * 2.3);
    let id = Id::new(("knob", format!("{p:?}")));
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let mut v = e.get(p);
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let d = resp.drag_delta();
        v += (d.x - d.y) / if fine { 900.0 } else { 220.0 } / s.max(0.3);
    }
    if resp.hovered() {
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if scroll != 0.0 {
            v += scroll.signum() * 0.02 * if e.song.invert_wheel { -1.0 } else { 1.0 };
        }
    }
    if resp.double_clicked() {
        v = Engine::default_of(p);
    }
    v = v.clamp(0.0, 1.0);
    if (v - e.get(p)).abs() > 1e-6 {
        e.set(p, v);
    }
    let learn = e.midi_learn == Some(p);
    let mapped = e.song.cc_map.iter().find(|(_, q)| *q == p).map(|(c, _)| *c);
    resp.clone().on_hover_text(format!(
        "{}: {}{}",
        param_label(p),
        if matches!(p, P::Pan(_)) { format!("{:+}", ((v - 0.5) * 100.0).round() as i32) } else { format!("{}", (v * 100.0).round() as i32) },
        mapped.map(|c| format!("  (MIDI CC {c})")).unwrap_or_default()
    ));
    resp.context_menu(|ui| {
        if ui.button("Learn MIDI CC").clicked() {
            e.midi_learn = Some(p);
            ui.close_menu();
        }
        if ui.button("Forget MIDI CC").clicked() {
            e.song.cc_map.retain(|(_, q)| *q != p);
            ui.close_menu();
        }
        if ui.button("Reset to default").clicked() {
            e.set(p, Engine::default_of(p));
            ui.close_menu();
        }
    });

    // drawing: the pointer glides to the value instead of jumping
    let shown = ease(ui, id.with("anim"), v, 0.07);
    let hov = ui.ctx().animate_bool_with_time(id.with("hov"), resp.hovered() || resp.dragged(), 0.15);
    let painter = ui.painter();
    let c = cv.p(cx, cy);
    let rr = r * s;
    let at = |f: f32, rad: f32| {
        let a = (-135.0 + 270.0 * f).to_radians();
        c + Vec2::new(a.sin(), -a.cos()) * rad
    };
    if ticks > 0 {
        for t in 0..ticks {
            let f = t as f32 / (ticks - 1) as f32;
            let long = ticks > 20 && t % 5 == 0;
            let (r0, r1) = if ticks > 20 { (1.10, if long { 1.34 } else { 1.24 }) } else { (1.16, 1.30) };
            painter.line_segment([at(f, rr * r0), at(f, rr * r1)], Stroke::new(1.3 * s, Color32::from_rgb(96, 104, 114)));
        }
    }
    // the value as an arc around the knob
    let col = if learn { Color32::from_rgb(80, 220, 255) } else { KNOB_PTR };
    let ring = rr * 1.07;
    let track: Vec<Pos2> = (0..=48).map(|k| at(k as f32 / 48.0, ring)).collect();
    painter.add(Shape::line(track, Stroke::new(2.2 * s, Color32::from_black_alpha(40))));
    let (a0, a1) = if matches!(p, P::Pan(_)) { (shown.min(0.5), shown.max(0.5)) } else { (0.0, shown) };
    let n = ((a1 - a0) * 48.0).ceil().max(1.0) as usize;
    if a1 - a0 > 0.002 {
        let arc: Vec<Pos2> = (0..=n).map(|k| at(a0 + (a1 - a0) * k as f32 / n as f32, ring)).collect();
        painter.add(Shape::line(arc, Stroke::new(2.2 * s, mix(col, Color32::WHITE, 0.25 * hov))));
    }
    // soft shadow, then a dark rim and a top-lit cap
    for k in 0..6 {
        let g = k as f32 * 0.9 * s;
        painter.circle_filled(c + Vec2::new(0.0, 2.6 * s), rr + g, Color32::from_black_alpha(18 - 3 * k as u8));
    }
    painter.circle_filled(c, rr, Color32::from_rgb(22, 23, 26));
    let steps = 14;
    for k in 0..steps {
        let f = k as f32 / steps as f32;
        let g = (46.0 + 34.0 * f + 10.0 * hov) as u8;
        painter.circle_filled(c - Vec2::new(0.0, rr * 0.16 * f), rr * (0.9 - 0.42 * f), Color32::from_rgb(g, g, g.saturating_add(3)));
    }
    painter.circle_stroke(c, rr * 0.9, Stroke::new(1.0 * s, Color32::from_white_alpha(34)));
    let tip = at(shown, rr * 0.84);
    let base = at(shown, rr * 0.42);
    painter.line_segment([base, tip], Stroke::new(rr * 0.13, col));
    painter.circle_filled(tip, rr * 0.065, col);
    painter.circle_filled(base, rr * 0.065, col);
}

fn label2(ui: &Ui, cv: Cv, x: f32, y: f32, s: &str) {
    let lines: Vec<&str> = s.split('\n').collect();
    let n = lines.len() as f32;
    for (i, l) in lines.iter().enumerate() {
        text(ui, cv, x, y - (n - 1.0) * 15.0 + i as f32 * 15.0, l, 15.5, INK, Align2::CENTER_CENTER);
    }
}

pub struct DrawInfo<'a> {
    pub sound: Option<&'a str>,
    pub midi: bool,
    /// running inside a DAW as a VST3 / CLAP plug-in
    pub plugin: bool,
}

pub fn draw(ctx: &egui::Context, engine: &std::sync::Mutex<Engine>, view: &mut View, info: &DrawInfo) {
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::from_rgb(20, 20, 20))).show(ctx, |ui| draw_in(ui, engine, view, info));
}

/// The whole instrument inside `ui` (the stand-alone window or the plug-in's window).
pub fn draw_in(ui: &mut Ui, engine: &std::sync::Mutex<Engine>, view: &mut View, info: &DrawInfo) {
    let ctx = &ui.ctx().clone();
    install_fonts(ctx);
    // new fonts take effect from the next frame
    if !ctx.fonts(|f| f.families().contains(&egui::FontFamily::Name("bold".into()))) {
        ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(20, 20, 20));
        ctx.request_repaint();
        return;
    }
    let Ok(mut guard) = engine.lock() else { return };
    let e: &mut Engine = &mut guard;
    let compact = e.song.compact;
    let h = canvas_height(compact, view.edit_open);

    // keyboard: space = start/stop
    if !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
        if e.playing {
            e.stop();
        } else {
            e.start();
        }
    }
    let mut toggle_edit = false;

    ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(20, 20, 20));
    {
        let avail = ui.max_rect();
        let s = (avail.width() / W).min(avail.height() / h);
        let o = Pos2::new(avail.min.x + (avail.width() - W * s) / 2.0, avail.min.y);
        let cv = Cv { o, s };
        // keep the zoom when the panel height changes
        if !info.plugin && view.last_h != 0.0 && (view.last_h - h).abs() > 1.0 {
            let sc = (avail.width() / W).min(avail.height() / view.last_h);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(W * sc, h * sc)));
        }
        view.last_h = h;
        // the original shows the zoom while the window is resized
        let now_t = ui.input(|i| i.time);
        if (s - view.last_scale).abs() > 0.002 {
            if view.last_scale > 0.0 {
                view.zoom_until = now_t + 1.2;
            }
            view.last_scale = s;
        }
        if now_t < view.zoom_until {
            let r = Rect::from_center_size(cv.p(W / 2.0, h / 2.0), Vec2::new(220.0 * s, 70.0 * s));
            ui.painter().rect_filled(r, 10.0 * s, Color32::from_black_alpha(128));
            ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("ZOOM {:.0}%", s * 100.0), cv.f(28.0), Color32::from_rgb(255, 96, 96));
            ctx.request_repaint();
        }

        let top_compact = compact || view.edit_open;
        let top_h = if view.edit_open { 578.0 } else { h };
        draw_base(ui, cv, 0.0, top_h);
        if top_compact {
            draw_top(ui, cv, e, view, 0.0, 0.0, true, &mut toggle_edit);
        } else {
            draw_top(ui, cv, e, view, 237.0, 347.0, false, &mut toggle_edit);
        }
        if view.edit_open {
            draw_base(ui, cv, 578.0, H_EDIT);
            draw_edit(ui, cv, e, view, 578.0);
        }
        // bottom shadow line
        ui.painter().rect_filled(cv.r(0.0, h - 5.0, W, h), 0.0, Color32::from_rgb(30, 30, 30));
    }

    if toggle_edit {
        view.edit_open = !view.edit_open;
    }
    draw_overlays(ctx, e, view, info);
    if e.song.low_cpu && e.playing {
        ctx.request_repaint_after(std::time::Duration::from_millis(40));
    } else if e.playing || e.peak > 0.001 || e.midi_learn.is_some() {
        ctx.request_repaint();
    } else {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

fn draw_base(ui: &Ui, cv: Cv, y0: f32, y1: f32) {
    vgrad(ui, cv.r(0.0, y0, W, y1), BG_TOP, BG_BOT);
    // wooden-olive side cheeks
    hgrad(ui, cv.r(0.0, y0, 23.0, y1), Color32::from_rgb(62, 70, 82), Color32::from_rgb(48, 55, 66));
    hgrad(ui, cv.r(1577.0, y0, W, y1), Color32::from_rgb(48, 55, 66), Color32::from_rgb(34, 39, 48));
    ui.painter().line_segment([cv.p(23.0, y0), cv.p(23.0, y1)], Stroke::new(1.0 * cv.s, Color32::from_rgb(40, 46, 56)));
    ui.painter().line_segment([cv.p(1577.0, y0), cv.p(1577.0, y1)], Stroke::new(1.0 * cv.s, Color32::from_rgb(190, 190, 180)));
    if y0 == 0.0 {
        ui.painter().rect_filled(cv.r(0.0, 0.0, W, 3.0), 0.0, Color32::BLACK);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_top(ui: &Ui, cv: Cv, e: &mut Engine, view: &mut View, ky: f32, by: f32, compact: bool, toggle_edit: &mut bool) {
    let s = cv.s;
    let title = Color32::from_rgb(34, 48, 68);
    // ---- header ----
    // the name on one line: LINUX in teal, 9009 in navy right after it
    let (lx, ly, lsize, nsize) = if compact { (60.0, 33.0, 40.0, 50.0) } else { (108.0, 262.0, 60.0, 78.0) };
    let lw = ui.painter().layout_no_wrap("LINUX".into(), cv.b(lsize * 0.92), ORANGE).size().x / s;
    bold(ui, cv, lx, ly + (nsize - lsize) * 0.16, "LINUX", lsize, ORANGE, Align2::LEFT_CENTER);
    heavy(ui, cv, lx + lw + 10.0, ly, "9009", nsize, title, Align2::LEFT_CENTER);
    if compact {
        spaced(ui, cv, 1540.0, 39.0, "DRUM MACHINE", 33.0, 32.5, title);
    } else {
        spaced(ui, cv, 1462.0, 276.0, "DRUM MACHINE", 34.0, 30.5, title);
    }

    // ---- instrument sections ----
    let hy = 63.0 + ky;
    let sections: [(f32, f32, &str); 10] = [
        (63.0, 220.0, "TOTAL ACCENT"),
        (228.0, 384.0, "BASS DRUM"),
        (393.0, 549.0, "SNARE DRUM"),
        (558.0, 714.0, "LOW TOM"),
        (723.0, 879.0, "MID TOM"),
        (888.0, 1044.0, "HI TOM"),
        (1053.0, 1129.0, "RIM"),
        (1137.0, 1209.0, "CLAP"),
        (1218.0, 1374.0, "HI HAT"),
        (1383.0, 1539.0, "CYMBAL"),
    ];
    for (i, (x0, x1, name)) in sections.iter().enumerate() {
        let r = cv.r(*x0, hy, *x1, hy + 22.0);
        round_grad(ui, r, 4.0 * s, Color32::from_rgb(48, 64, 88), SLATE);
        bold(ui, cv, (x0 + x1) / 2.0, hy + 11.5, name, 15.0, ORANGE, Align2::CENTER_CENTER);
        if i == 0 {
            // TOTAL ACCENT header selects the accent row for step input
            let resp = ui.interact(r, Id::new("acc_hdr"), Sense::click());
            if resp.clicked() {
                view.sel_row = 0;
            }
            if view.sel_row == 0 {
                ui.painter().rect_stroke(r.expand(1.0 * s), 0.0, Stroke::new(2.0 * s, Color32::from_rgb(230, 30, 30)), StrokeKind::Outside);
            }
        }
    }
    for x in [59.0, 224.0, 389.0, 554.0, 719.0, 884.0, 1049.0, 1213.0, 1378.0, 1543.0] {
        ui.painter().line_segment([cv.p(x, hy), cv.p(x, hy + 222.0)], Stroke::new(2.0 * s, SLATE));
    }
    let r1 = 145.0 + ky;
    let r2 = 250.0 + ky;
    let l1 = 100.0 + ky;
    let l2 = 206.0 + ky;
    knob(ui, cv, e, 143.0, r1, 26.0, P::Accent, 11);
    if !view.panel_gp {
        let ks: Vec<(f32, bool, &str, P)> = vec![
            (266.0, false, "TUNE", P::Tune(BD)),
            (347.0, false, "LEVEL", P::Level(BD)),
            (266.0, true, "ATTACK", P::Attack),
            (347.0, true, "DECAY", P::Decay(BD)),
            (431.0, false, "TUNE", P::Tune(SD)),
            (512.0, false, "LEVEL", P::Level(SD)),
            (431.0, true, "TONE", P::Tone),
            (512.0, true, "SNAPPY", P::Snappy),
            (596.0, false, "TUNE", P::Tune(LT)),
            (677.0, false, "LEVEL", P::Level(LT)),
            (596.0, true, "DECAY", P::Decay(LT)),
            (761.0, false, "TUNE", P::Tune(MT)),
            (842.0, false, "LEVEL", P::Level(MT)),
            (761.0, true, "DECAY", P::Decay(MT)),
            (926.0, false, "TUNE", P::Tune(HT)),
            (1007.0, false, "LEVEL", P::Level(HT)),
            (926.0, true, "DECAY", P::Decay(HT)),
            (1091.0, false, "LEVEL", P::Level(RS)),
            (1172.0, false, "LEVEL", P::Level(CP)),
            (1256.0, false, "LEVEL", P::Level(CH)),
            (1337.0, false, "LEVEL", P::Level(OH)),
            (1256.0, true, "CH\nDECAY", P::Decay(CH)),
            (1337.0, true, "OH\nDECAY", P::Decay(OH)),
            (1421.0, false, "LEVEL", P::Level(CC)),
            (1502.0, false, "LEVEL", P::Level(RC)),
            (1421.0, true, "CRASH\nTUNE", P::Tune(CC)),
            (1502.0, true, "RIDE\nTUNE", P::Tune(RC)),
        ];
        for (x, second, lbl, p) in ks {
            label2(ui, cv, x, if second { l2 } else { l1 }, lbl);
            knob(ui, cv, e, x, if second { r2 } else { r1 }, 26.0, p, 11);
        }
    } else {
        let gp: [(f32, usize, &str, &str); 11] = [
            (306.0, BD, "GAIN", "PAN"),
            (471.0, SD, "GAIN", "PAN"),
            (636.0, LT, "GAIN", "PAN"),
            (801.0, MT, "GAIN", "PAN"),
            (966.0, HT, "GAIN", "PAN"),
            (1091.0, RS, "GAIN", "PAN"),
            (1172.0, CP, "GAIN", "PAN"),
            (1256.0, CH, "GAIN", "CH\nPAN"),
            (1337.0, OH, "GAIN", "OH\nPAN"),
            (1421.0, CC, "GAIN", "CRASH\nPAN"),
            (1502.0, RC, "GAIN", "RIDE\nPAN"),
        ];
        for (x, i, a, b) in gp {
            label2(ui, cv, x, l1, a);
            knob(ui, cv, e, x, r1, 26.0, P::Gain(i), 11);
            label2(ui, cv, x, l2, b);
            knob(ui, cv, e, x, r2, 26.0, P::Pan(i), 11);
        }
    }

    // ---- variation A–H ----
    let t = e.now();
    let blink = (t * 4.0) as i64 % 2 == 0;
    let shift = ui.input(|i| i.modifiers.shift);
    for v in 0..8 {
        let cx = [101.0, 182.0, 266.0, 347.0][v % 4];
        let cy = if v < 4 { 344.0 } else { 392.0 } + ky;
        let rect = cv.rc(cx, cy, 32.0, 32.0);
        let resp = ui.interact(rect, Id::new(("var", v)), Sense::click());
        if resp.clicked() {
            if shift {
                let mut set = e.pending_vars.clone().unwrap_or_else(|| e.play_vars.clone());
                if let Some(pos) = set.iter().position(|&x| x == v) {
                    if set.len() > 1 {
                        set.remove(pos);
                    }
                } else {
                    set.push(v);
                }
                e.select_vars(set);
            } else {
                e.select_vars(vec![v]);
                if !e.playing {
                    view.edit_var = v;
                }
            }
        }
        let in_set = e.play_vars.contains(&v);
        let pending = e.pending_vars.as_ref().map(|p| p.contains(&v)).unwrap_or(false);
        let lit = if e.playing && e.cur_var == v {
            if blink { Some(Color32::from_rgb(235, 30, 45)) } else { Some(Color32::from_rgb(120, 20, 28)) }
        } else if pending {
            if blink { Some(Color32::from_rgb(240, 130, 40)) } else { None }
        } else if in_set {
            Some(Color32::from_rgb(220, 28, 42))
        } else {
            None
        };
        black_button(ui, cv, rect, lit, resp.is_pointer_button_down_on());
        let letter = (b'A' + v as u8) as char;
        text(ui, cv, cx, cy, &letter.to_string(), 15.0, if lit.is_some() { Color32::from_rgb(40, 0, 0) } else { Color32::from_rgb(120, 120, 120) }, Align2::CENTER_CENTER);
    }

    // ---- patch section ----
    let py = 298.0 + ky;
    ui.painter().rect_stroke(cv.r(389.0, py, 884.0, py + 130.0), 8.0 * s, Stroke::new(2.0 * s, SLATE), StrokeKind::Middle);
    orange_label(ui, cv, 404.0, py + 14.0, 476.0, py + 36.0);
    text(ui, cv, 440.0, py + 25.0, "LIST", 16.0, Color32::from_rgb(255, 248, 240), Align2::CENTER_CENTER);
    let list_btn = cv.r(486.0, py + 9.0, 518.0, py + 41.0);
    let rl = ui.interact(list_btn, Id::new("list_btn"), Sense::click());
    black_button(ui, cv, list_btn, if view.overlay == Overlay::List { Some(Color32::from_rgb(220, 40, 40)) } else { None }, rl.is_pointer_button_down_on());
    let rl2 = ui.interact(cv.r(404.0, py + 14.0, 476.0, py + 36.0), Id::new("list_lbl"), Sense::click());
    if rl.clicked() || rl2.clicked() {
        view.overlay = if view.overlay == Overlay::List { Overlay::None } else { Overlay::List };
        view.list_kit = false;
        view.list_sel = e.song.pat_slot;
    }
    // bank display + level meter
    let bank_rect = cv.r(526.0, py + 9.0, 757.0, py + 40.0);
    lcd(ui, cv, bank_rect);
    let bank_name = e.song.banks.get(e.song.bank).map(|b| b.name.clone()).unwrap_or_default();
    let msg = view.message.clone().filter(|(_, until)| *until > ui.input(|i| i.time));
    ui.painter().text(cv.p(536.0, py + 25.0), Align2::LEFT_CENTER, msg.as_ref().map(|m| m.0.as_str()).unwrap_or(bank_name.as_str()), cv.m(16.0), LCD_TEXT);
    let meter = cv.r(526.0, py + 44.0, 757.0, py + 49.0);
    ui.painter().rect_filled(meter, 0.0, Color32::from_rgb(30, 5, 5));
    let lvl = (e.peak.max(1e-5).log10() * 20.0 + 48.0).clamp(0.0, 48.0) / 48.0;
    if lvl > 0.0 {
        let mrect = Rect::from_min_max(meter.min, Pos2::new(meter.min.x + meter.width() * lvl, meter.max.y));
        hgrad(ui, mrect, Color32::from_rgb(150, 20, 10), Color32::from_rgb(255, 90, 40));
    }
    // tempo display (stand-alone needs its own clock)
    let trect = cv.r(767.0, py + 9.0, 875.0, py + 40.0);
    lcd(ui, cv, trect);
    let tr = ui.interact(trect, Id::new("tempo"), Sense::click_and_drag());
    if tr.dragged() {
        let d = tr.drag_delta();
        let fine = ui.input(|i| i.modifiers.shift);
        e.song.tempo = (e.song.tempo + (d.x - d.y) * if fine { 0.02 } else { 0.25 } / s.max(0.3)).clamp(40.0, 300.0);
    }
    if tr.hovered() {
        let sc = ui.input(|i| i.raw_scroll_delta.y);
        if sc != 0.0 {
            e.song.tempo = (e.song.tempo + sc.signum() * if e.song.invert_wheel { -1.0 } else { 1.0 }).round().clamp(40.0, 300.0);
        }
    }
    if tr.double_clicked() {
        e.song.tempo = 125.0;
    }
    tr.on_hover_text("TEMPO (BPM): drag up/down or use the mouse wheel; Shift = fine; double-click = 125");
    ui.painter().text(cv.p(871.0, py + 25.0), Align2::RIGHT_CENTER, format!("{:5.1}", e.tempo()), cv.m(16.0), LCD_TEXT);
    ui.painter().text(cv.p(772.0, py + 16.0), Align2::LEFT_CENTER, "BPM", cv.m(8.0), Color32::from_rgb(200, 50, 30));

    // pattern / kit rows
    for (k, label) in ["PATTERN", "KIT"].iter().enumerate() {
        let y = py + 68.0 + k as f32 * 38.0;
        text(ui, cv, 519.0, y, label, 16.0, INK, Align2::RIGHT_CENTER);
        let d = cv.r(527.0, y - 15.5, 757.0, y + 15.5);
        lcd(ui, cv, d);
        let left = cv.r(527.0, y - 15.5, 544.0, y + 15.5);
        let right = cv.r(727.0, y - 15.5, 757.0, y + 15.5);
        let rl = ui.interact(left, Id::new(("prev", k)), Sense::click());
        let rr = ui.interact(right, Id::new(("next", k)), Sense::click());
        black_button(ui, cv, left, None, rl.is_pointer_button_down_on());
        black_button(ui, cv, right, None, rr.is_pointer_button_down_on());
        text(ui, cv, 535.5, y, "◀", 10.0, Color32::from_rgb(150, 150, 150), Align2::CENTER_CENTER);
        text(ui, cv, 742.0, y, "▶", 10.0, Color32::from_rgb(150, 150, 150), Align2::CENTER_CENTER);
        let bank = e.song.bank.min(e.song.banks.len() - 1);
        let mid = cv.r(545.0, y - 15.5, 726.0, y + 15.5);
        let rm = ui.interact(mid, Id::new(("disp", k)), Sense::click());
        if rm.clicked() {
            view.overlay = Overlay::List;
            view.list_kit = k == 1;
            view.list_sel = if k == 0 { e.song.pat_slot } else { e.song.kit_slot };
        }
        let step: i32 = if rl.clicked() { -1 } else if rr.clicked() { 1 } else { 0 };
        if k == 0 {
            if step != 0 {
                e.song.pat_slot = (e.song.pat_slot as i32 + step).rem_euclid(NSLOTS as i32) as usize;
                let p = e.song.banks[bank].patterns[e.song.pat_slot].clone();
                e.song.take_pattern(p);
            }
            ui.painter().text(cv.p(550.0, y), Align2::LEFT_CENTER, format!("{:03} {}", e.song.pat_slot + 1, e.song.pattern.name), cv.m(15.0), LCD_TEXT);
        } else {
            if step != 0 {
                e.song.kit_slot = (e.song.kit_slot as i32 + step).rem_euclid(NSLOTS as i32) as usize;
                e.song.kit = e.song.banks[bank].kits[e.song.kit_slot].clone();
            }
            ui.painter().text(cv.p(550.0, y), Align2::LEFT_CENTER, format!("{:03} {}", e.song.kit_slot + 1, e.song.kit.name), cv.m(15.0), LCD_TEXT);
        }
        let wr = cv.r(767.0, y - 15.0, 797.0, y + 15.0);
        let rw = ui.interact(wr, Id::new(("write", k)), Sense::click());
        black_button(ui, cv, wr, None, rw.is_pointer_button_down_on());
        text(ui, cv, 805.0, y, "WRITE", 16.0, INK, Align2::LEFT_CENTER);
        if rw.clicked() {
            if k == 0 {
                e.song.banks[bank].patterns[e.song.pat_slot] = e.song.pattern_to_write();
                view.message = Some((format!("PATTERN {:03} WRITTEN", e.song.pat_slot + 1), ui.input(|i| i.time) + 1.5));
            } else {
                e.song.banks[bank].kits[e.song.kit_slot] = e.song.kit.clone();
                view.message = Some((format!("KIT {:03} WRITTEN", e.song.kit_slot + 1), ui.input(|i| i.time) + 1.5));
            }
        }
    }

    // ---- volume / shuffle ----
    text(ui, cv, 1005.0, 302.0 + ky, "VOLUME", 16.0, INK, Align2::CENTER_CENTER);
    knob(ui, cv, e, 1007.0, 370.0 + ky, 41.0, P::Volume, 51);
    text(ui, cv, 1128.0, 323.0 + ky, "SHUFFLE", 16.0, INK, Align2::CENTER_CENTER);
    knob(ui, cv, e, 1131.0, 368.0 + ky, 25.0, P::Shuffle, 7);

    // ---- PANEL / OPTION / HELP / ABOUT ----
    orange_label(ui, cv, 1218.0, 312.0 + ky, 1294.0, 334.0 + ky);
    orange_label(ui, cv, 1301.0, 312.0 + ky, 1540.0, 334.0 + ky);
    let fx = [(1256.0, "PANEL"), (1339.0, "OPTION"), (1420.0, "HELP"), (1501.0, "ABOUT")];
    for (i, (x, name)) in fx.iter().enumerate() {
        text(ui, cv, *x, 323.5 + ky, name, 16.0, Color32::from_rgb(255, 248, 240), Align2::CENTER_CENTER);
        let bx = [1256.0, 1337.0, 1421.0, 1502.0][i];
        let rect = cv.rc(bx, 368.0 + ky, 32.0, 32.0);
        if i == 1 {
            view.opt_anchor = rect.center_bottom();
        }
        let r = ui.interact(rect, Id::new(("fn", i)), Sense::click());
        let on = match i {
            0 => view.panel_gp,
            1 => view.overlay == Overlay::Option,
            2 => view.overlay == Overlay::Help,
            _ => view.overlay == Overlay::About,
        };
        black_button(ui, cv, rect, if on { Some(Color32::from_rgb(0, 172, 182)) } else { None }, r.is_pointer_button_down_on());
        if r.clicked() {
            match i {
                0 => view.panel_gp = !view.panel_gp,
                1 => view.overlay = if on { Overlay::None } else { Overlay::Option },
                2 => view.overlay = if on { Overlay::None } else { Overlay::Help },
                _ => view.overlay = if on { Overlay::None } else { Overlay::About },
            }
        }
    }

    // ---- scale guide rows (original layout only) ----
    if !compact {
        let groups = [6usize, 3, 8, 4];
        let scale_row = [3usize, 1, 2, 0][e.song.pattern.scale as usize % 4];
        for (row, &g) in groups.iter().enumerate() {
            let y = 675.0 + 26.0 * row as f32;
            let mut k = 0;
            while k < 16 {
                let x0 = 228.0 + k as f32 * 82.0;
                let x1 = (228.0 + (k + g) as f32 * 82.0 - 6.0).min(1533.0);
                let col = if row == scale_row { Color32::from_rgb(52, 68, 90) } else { Color32::from_rgb(36, 50, 70) };
                ui.painter().rect_filled(cv.r(x0, y, x1, y + 20.0), 4.0 * s, col);
                // notes at each beat of the group
                let beats = match g {
                    6 => 3,
                    3 => 3,
                    8 => 1,
                    _ => 1,
                };
                for b in 0..beats {
                    let nx = x0 + 34.0 + b as f32 * ((x1 - x0) / beats as f32);
                    if nx < x1 - 8.0 {
                        note_glyph(ui, cv, nx, y + 14.0, 10.0, g == 6 || g == 3);
                    }
                }
                if g == 6 || g == 3 {
                    // triplet bracket
                    let st = Stroke::new(1.0 * s, Color32::from_rgb(215, 215, 210));
                    ui.painter().line_segment([cv.p(x0 + 30.0, y + 5.0), cv.p(x1 - 12.0, y + 5.0)], st);
                }
                k += g;
            }
        }
    }

    // ---- START / STOP / EDIT box ----
    let (bx0, bx1) = if compact { (428.0, 578.0) } else { (675.0, 925.0) };
    ui.painter().rect_stroke(cv.r(59.0, bx0, 222.0, bx1), 8.0 * s, Stroke::new(2.0 * s, SLATE), StrokeKind::Middle);
    text(ui, cv, 101.0, 444.0 + by, "START", 16.0, INK, Align2::CENTER_CENTER);
    text(ui, cv, 181.0, 444.0 + by, "STOP", 15.0, INK, Align2::CENTER_CENTER);
    for (k, x) in [100.0f32, 181.0].iter().enumerate() {
        let rect = cv.rc(*x, 485.0 + by, 58.0, 58.0);
        let r = ui.interact(rect, Id::new(("ss", k)), Sense::click());
        let pressed = r.is_pointer_button_down_on() || (k == 0 && e.playing);
        cream_key(ui, cv, rect, pressed);
        if r.clicked() {
            if k == 0 {
                e.start();
            } else {
                e.stop();
            }
        }
    }
    text(ui, cv, 133.0, 549.0 + by, "EDIT", 16.0, INK, Align2::CENTER_CENTER);
    let er = cv.rc(182.0, 548.0 + by, 36.0, 36.0);
    let r = ui.interact(er, Id::new("edit"), Sense::click());
    black_button(ui, cv, er, Some(if view.edit_open { Color32::from_rgb(241, 0, 51) } else { Color32::from_rgb(110, 70, 72) }), r.is_pointer_button_down_on());
    if r.clicked() {
        *toggle_edit = true;
    }

    // ---- 16 step keys ----
    for x in [224.0, 389.0, 554.0, 719.0, 884.0, 1049.0, 1213.0, 1378.0, 1543.0] {
        ui.painter().line_segment([cv.p(x, 432.0 + by), cv.p(x, 518.0 + by)], Stroke::new(2.0 * s, SLATE));
    }
    let var_idx = if view.follow && e.playing { e.cur_var } else { view.edit_var };
    let row = view.sel_row.min(NROWS - 1);
    let last = e.song.pattern.vars[var_idx].last[row] as usize;
    let running = if e.playing && e.cur_var == var_idx { e.row_step[row] } else { -1 };
    for i in 0..16 {
        let x = STEP_X[i];
        text(ui, cv, x, 444.0 + by, &(i + 1).to_string(), 15.0, INK, Align2::CENTER_CENTER);
        let rect = cv.rc(x, 485.0 + by, 58.0, 58.0);
        let r = ui.interact(rect, Id::new(("step", i)), Sense::click());
        if r.clicked() {
            let st = &mut e.song.pattern.vars[var_idx].steps[row][i];
            let weak = shift || view.weak_mode;
            if st.on && st.weak == weak {
                *st = Step::default();
            } else {
                *st = Step { on: true, weak, ..Default::default() };
            }
        }
        if r.secondary_clicked() {
            let st = &mut e.song.pattern.vars[var_idx].steps[row][i];
            cycle_special(st, e.song.pattern.sub_type);
        }
        let st = e.song.pattern.vars[var_idx].steps[row][i];
        let mut led = st.on;
        if running == i as i32 {
            led = !led;
        }
        step_key(ui, cv, rect, led, st.weak, i >= last, r.is_pointer_button_down_on());
    }

    // ---- instrument pads ----
    let gy = 520.0 + by;
    ui.painter().rect_filled(cv.r(228.0, gy, 1540.0, gy + 22.0), 0.0, Color32::from_rgb(36, 50, 70));
    let pads: [(f32, f32, &[(&str, usize)]); 8] = [
        (228.0, 384.0, &[("BASS DRUM", BD)]),
        (393.0, 549.0, &[("SNARE DRUM", SD)]),
        (558.0, 714.0, &[("LOW TOM", LT)]),
        (723.0, 879.0, &[("MID TOM", MT)]),
        (888.0, 1044.0, &[("HI TOM", HT)]),
        (1053.0, 1209.0, &[("RIM", RS), ("CLAP", CP)]),
        (1218.0, 1374.0, &[("CLOSED", CH), ("OPEN", OH), ("CLOSED", CH)]),
        (1383.0, 1539.0, &[("CRASH", CC), ("RIDE", RC)]),
    ];
    let ty = 552.0 + by;
    for (pi, (x0, x1, parts)) in pads.iter().enumerate() {
        let rect = cv.r(*x0, ty, *x1, ty + 25.0);
        ui.painter().rect_filled(rect, 4.0 * s, Color32::from_rgb(208, 209, 202));
        ui.painter().rect_stroke(rect, 4.0 * s, Stroke::new(2.0 * s, SLATE), StrokeKind::Inside);
        // little notch to the grey bar
        let mx = (x0 + x1) / 2.0;
        ui.painter().line_segment([cv.p(mx - 14.0, ty), cv.p(mx - 8.0, ty - 5.0)], Stroke::new(2.0 * s, SLATE));
        ui.painter().line_segment([cv.p(mx - 8.0, ty - 5.0), cv.p(mx + 8.0, ty - 5.0)], Stroke::new(2.0 * s, SLATE));
        ui.painter().line_segment([cv.p(mx + 8.0, ty - 5.0), cv.p(mx + 14.0, ty)], Stroke::new(2.0 * s, SLATE));
        let n = parts.len() as f32;
        let w = (x1 - x0) / n;
        for (k, (name, inst)) in parts.iter().enumerate() {
            let a = x0 + w * k as f32;
            let prect = cv.r(a, ty, a + w, ty + 25.0);
            let r = ui.interact(prect, Id::new(("pad", pi, k)), Sense::click());
            if r.is_pointer_button_down_on() && ui.input(|i| i.pointer.any_pressed()) {
                let vel = if shift { 0.5 } else { 0.85 };
                e.hit(*inst, vel);
                view.sel_row = inst + 1;
            }
            let small = parts.len() == 3;
            text(ui, cv, a + w / 2.0, ty + 13.0, name, if small { 13.0 } else { 15.0 }, INK, Align2::CENTER_CENTER);
            // red light in the grey bar: selected instrument, flash on hits
            let sel = view.sel_row == inst + 1 && !(pi == 6 && k == 2);
            let age = (t - e.last_hit[*inst]) as f32;
            let flash = if age >= 0.0 && age < 0.12 && !(pi == 6 && k == 2) { 1.0 - age / 0.12 } else { 0.0 };
            if sel || flash > 0.0 {
                let lr = cv.r(a + 6.0, gy + 6.0, a + w - 6.0, gy + 16.0);
                let base = if sel { 200.0 } else { 90.0 };
                let v = (base + 55.0 * flash) as u8;
                ui.painter().rect_filled(lr.expand(3.0 * s), 4.0 * s, Color32::from_rgba_unmultiplied(255, 30, 30, 50));
                ui.painter().rect_filled(lr, 3.0 * s, Color32::from_rgb(v.max(120), 20, 24));
            }
        }
    }
}

fn cycle_special(st: &mut Step, sub_type: u8) {
    if !st.on {
        *st = Step { on: true, flam: true, ..Default::default() };
    } else if st.flam {
        st.flam = false;
        st.sub = sub_type.clamp(1, 3);
    } else if st.sub > 0 {
        st.sub = 0;
    } else {
        st.flam = true;
    }
}

fn cream_key(ui: &Ui, cv: Cv, rect: Rect, pressed: bool) {
    let s = cv.s;
    if !pressed {
        shadow(ui, rect, s);
    }
    let r = if pressed { rect.translate(Vec2::new(0.0, 2.0 * s)) } else { rect };
    let hov = hover_amt(ui, rect);
    round_grad(ui, r, 5.0 * s, mix(Color32::from_rgb(250, 249, 240), Color32::WHITE, hov), Color32::from_rgb(222, 220, 204));
    ui.painter().rect_stroke(r, 5.0 * s, Stroke::new(1.0 * s, Color32::from_rgb(150, 148, 132)), StrokeKind::Inside);
}

fn step_key(ui: &Ui, cv: Cv, rect: Rect, led: bool, weak: bool, beyond: bool, pressed: bool) {
    let s = cv.s;
    if !pressed {
        shadow(ui, rect, s);
    }
    let r = if pressed { rect.translate(Vec2::new(0.0, 2.0 * s)) } else { rect };
    let (top, bot) = if beyond { (Color32::from_rgb(150, 150, 150), Color32::from_rgb(118, 118, 120)) } else { (Color32::from_rgb(214, 214, 212), Color32::from_rgb(176, 176, 178)) };
    let hov = hover_amt(ui, rect);
    round_grad(ui, r, 5.0 * s, mix(top, Color32::WHITE, 0.25 * hov), bot);
    ui.painter().rect_stroke(r, 5.0 * s, Stroke::new(1.0 * s, Color32::from_rgb(96, 98, 104)), StrokeKind::Inside);
    let led_r = Rect::from_center_size(Pos2::new(r.center().x, r.min.y + 13.0 * s), Vec2::new(16.0 * s, 7.0 * s));
    // the LED fades in and out (a few milliseconds, like a real lamp) instead of blinking hard
    let target = if led { if weak { 0.55 } else { 1.0 } } else { 0.0 };
    let id = Id::new(("led", (rect.min.x * 4.0) as i32, (rect.min.y * 4.0) as i32));
    let l = ease(ui, id, target, 0.05);
    let c = mix(Color32::from_rgb(40, 40, 42), Color32::from_rgb(255, 34, 30), l);
    if l > 0.6 {
        ui.painter().rect_filled(led_r.expand(3.0 * s), 3.5 * s, Color32::from_rgba_unmultiplied(255, 40, 40, (70.0 * (l - 0.6) / 0.4) as u8));
    }
    ui.painter().rect_filled(led_r, 2.0 * s, c);
}

fn step_color(st: &Step) -> Color32 {
    if !st.on {
        return Color32::from_rgb(12, 12, 12);
    }
    let full = if st.sub > 0 {
        match st.sub {
            1 => Color32::from_rgb(90, 225, 240),
            2 => Color32::from_rgb(130, 225, 90),
            _ => Color32::from_rgb(80, 110, 225),
        }
    } else if st.flam {
        Color32::from_rgb(240, 228, 80)
    } else {
        Color32::from_rgb(240, 78, 96)
    };
    if st.weak {
        Color32::from_rgb(full.r() / 2 + 20, full.g() / 2 + 10, full.b() / 2 + 10)
    } else {
        full
    }
}

fn draw_edit(ui: &Ui, cv: Cv, e: &mut Engine, view: &mut View, y0: f32) {
    let s = cv.s;
    let y = |v: f32| y0 + v;
    let shift = ui.input(|i| i.modifiers.shift);
    let t = e.now();
    let blink = (t * 4.0) as i64 % 2 == 0;
    let border = Stroke::new(2.0 * s, SLATE);

    // EDIT VARIATION SELECT
    ui.painter().rect_stroke(cv.r(59.0, y(12.0), 401.0, y(121.0)), 0.0, border, StrokeKind::Middle);
    let shown_var = if view.follow && e.playing { e.cur_var } else { view.edit_var };
    for v in 0..8 {
        let cx = [85.0, 149.0, 213.0, 277.0][v % 4];
        let cy = if v < 4 { y(39.0) } else { y(74.0) };
        let rect = cv.rc(cx, cy, 32.0, 32.0);
        let r = ui.interact(rect, Id::new(("evar", v)), Sense::click());
        if r.clicked() {
            view.edit_var = v;
            view.follow = false;
        }
        let lit = if shown_var == v {
            Some(Color32::from_rgb(238, 130, 20))
        } else if e.playing && e.cur_var == v && blink {
            Some(Color32::from_rgb(150, 80, 20))
        } else {
            None
        };
        black_button(ui, cv, rect, lit, r.is_pointer_button_down_on());
        let letter = ((b'A' + v as u8) as char).to_string();
        text(ui, cv, cx, cy, &letter, 15.0, if lit.is_some() { Color32::from_rgb(50, 20, 0) } else { Color32::from_rgb(120, 120, 120) }, Align2::CENTER_CENTER);
        r.context_menu(|ui| {
            if ui.button("Copy").clicked() {
                view.clip_var = Some(e.song.pattern.vars[v].clone());
                ui.close_menu();
            }
            if ui.add_enabled(view.clip_var.is_some(), egui::Button::new("Paste")).clicked() {
                if let Some(c) = view.clip_var.clone() {
                    e.song.pattern.vars[v] = c;
                }
                ui.close_menu();
            }
            if ui.button("Clear").clicked() {
                e.song.pattern.vars[v] = Variation::default();
                ui.close_menu();
            }
            ui.menu_button("Swap with", |ui| {
                for w in 0..8 {
                    if w != v && ui.button(((b'A' + w as u8) as char).to_string()).clicked() {
                        e.song.pattern.vars.swap(v, w);
                        ui.close_menu();
                    }
                }
            });
        });
    }
    let cur = cv.rc(355.0, y(39.0), 32.0, 32.0);
    let r = ui.interact(cur, Id::new("current"), Sense::click());
    if r.clicked() {
        view.follow = !view.follow;
    }
    black_button(ui, cv, cur, if view.follow { Some(Color32::from_rgb(225, 28, 40)) } else { None }, r.is_pointer_button_down_on());
    text(ui, cv, 354.0, y(68.0), "CURRENT", 15.0, INK, Align2::CENTER_CENTER);
    text(ui, cv, 180.0, y(107.0), "EDIT VARIATION SELECT", 15.0, INK, Align2::CENTER_CENTER);

    // SCALE / LAST STEP / WEAK / FLAM / SUBSTEP
    let wide = |cx: f32| cv.rc(cx, y(38.0), 52.0, 24.0);
    let scale_r = wide(475.0);
    let r = ui.interact(scale_r, Id::new("scale"), Sense::click());
    if r.clicked() {
        e.song.pattern.scale = (e.song.pattern.scale + 1) % 4;
    }
    black_button(ui, cv, scale_r, None, r.is_pointer_button_down_on());
    r.on_hover_text(format!("SCALE: {}", SCALE_NAMES[e.song.pattern.scale as usize % 4]));
    text(ui, cv, 475.0, y(61.0), "SCALE", 15.0, INK, Align2::CENTER_CENTER);
    ui.painter().line_segment([cv.p(475.0, y(72.0)), cv.p(475.0, y(97.0))], Stroke::new(1.0 * s, INK));
    ui.painter().line_segment([cv.p(475.0, y(97.0)), cv.p(495.0, y(97.0))], Stroke::new(1.0 * s, INK));
    let groups = [6usize, 3, 8, 4];
    let scale_row = [3usize, 1, 2, 0][e.song.pattern.scale as usize % 4];
    for (row, &g) in groups.iter().enumerate() {
        let yy = y(76.0 + 12.0 * row as f32);
        let lit = row == scale_row;
        ui.painter().circle_filled(cv.p(520.0, yy + 3.0), 4.5 * s, if lit { Color32::from_rgb(255, 60, 40) } else { Color32::BLACK });
        let mut k = 0;
        while k < 16 {
            let x0 = 535.0 + k as f32 * 64.0;
            let x1 = (535.0 + (k + g) as f32 * 64.0 - 5.0).min(1557.0);
            ui.painter().rect_filled(cv.r(x0, yy, x1, yy + 6.0), 0.0, if lit { Color32::from_rgb(110, 120, 118) } else { Color32::from_rgb(40, 56, 78) });
            k += g;
        }
    }
    let lr = wide(630.0);
    let r = ui.interact(lr, Id::new("laststep"), Sense::click());
    if r.clicked() {
        view.last_mode = !view.last_mode;
    }
    black_button(ui, cv, lr, if view.last_mode && blink { Some(Color32::from_rgb(170, 80, 230)) } else if view.last_mode { Some(Color32::from_rgb(100, 50, 140)) } else { None }, r.is_pointer_button_down_on());
    text(ui, cv, 630.0, y(61.0), "LAST STEP", 15.0, INK, Align2::CENTER_CENTER);
    let wr = wide(758.0);
    let r = ui.interact(wr, Id::new("weak"), Sense::click());
    if r.clicked() {
        view.weak_mode = !view.weak_mode;
    }
    black_button(ui, cv, wr, if view.weak_mode { Some(Color32::from_rgb(225, 225, 225)) } else { None }, r.is_pointer_button_down_on());
    text(ui, cv, 758.0, y(61.0), "WEAK", 15.0, INK, Align2::CENTER_CENTER);
    for (k, (x0, x1, bx, name)) in [(845.0, 1016.0, 885.0, "FLAM"), (1037.0, 1208.0, 1077.0, "SUBSTEP")].iter().enumerate() {
        ui.painter().rect_stroke(cv.r(*x0, y(12.0), *x1, y(72.0)), 0.0, border, StrokeKind::Middle);
        let br = wide(*bx);
        let r = ui.interact(br, Id::new(("fs", k)), Sense::click());
        let on = if k == 0 { view.flam_mode } else { view.sub_mode };
        if r.clicked() {
            if k == 0 {
                view.flam_mode = !view.flam_mode;
                view.sub_mode = false;
            } else {
                view.sub_mode = !view.sub_mode;
                view.flam_mode = false;
            }
            view.last_mode = false;
        }
        let col = if k == 0 { Color32::from_rgb(235, 220, 60) } else { [Color32::from_rgb(90, 225, 240), Color32::from_rgb(130, 225, 90), Color32::from_rgb(80, 110, 225)][(e.song.pattern.sub_type.clamp(1, 3) - 1) as usize] };
        black_button(ui, cv, br, if on { Some(col) } else { None }, r.is_pointer_button_down_on());
        let d = cv.r(bx + 32.0, y(26.0), bx + 110.0, y(51.0));
        lcd(ui, cv, d);
        let rd = ui.interact(d, Id::new(("fsd", k)), Sense::click());
        if k == 0 {
            if rd.clicked() {
                e.song.pattern.flam_type = (e.song.pattern.flam_type + 1) % 9;
            }
            if rd.secondary_clicked() {
                e.song.pattern.flam_type = (e.song.pattern.flam_type + 8) % 9;
            }
            let ft = e.song.pattern.flam_type;
            ui.painter().text(d.center(), Align2::CENTER_CENTER, format!("TYPE{}", ft + 1), cv.m(13.0), LCD_TEXT);
            rd.on_hover_text(format!("FLAM TYPE {}: {} ms (click / right-click to change)", ft + 1, flam_ms(ft)));
        } else {
            if rd.clicked() {
                e.song.pattern.sub_type = e.song.pattern.sub_type % 3 + 1;
            }
            let st = e.song.pattern.sub_type.clamp(1, 3);
            ui.painter().text(d.center(), Align2::CENTER_CENTER, format!("TYPE{st}"), cv.m(13.0), LCD_TEXT);
            rd.on_hover_text(["SUB STEP TYPE 1: duplets", "SUB STEP TYPE 2: triplets", "SUB STEP TYPE 3: quadruplets"][(st - 1) as usize]);
        }
        text(ui, cv, (x0 + x1) / 2.0 + 15.0, y(61.0), name, 15.0, INK, Align2::CENTER_CENTER);
    }

    // shuffle label
    text(ui, cv, 475.0, y(135.0), "SHUFFLE", 15.0, INK, Align2::CENTER_CENTER);
    ui.painter().line_segment([cv.p(475.0, y(146.0)), cv.p(475.0, y(170.0))], Stroke::new(1.0 * s, INK));

    // grid background: quarter stripes and row shading
    let spq = SCALE_PER_QUARTER[e.song.pattern.scale as usize % 4] as usize;
    let col_x = |i: usize| 566.0 + i as f32 * 63.8;
    for r in [1usize, 2, 5, 6, 9, 10] {
        let cy = y(160.0 + 35.0 * r as f32);
        ui.painter().rect_filled(cv.r(535.0, cy - 17.0, 1557.0, cy + 17.0), 0.0, Color32::from_rgb(170, 172, 167));
    }
    for i in 0..16 {
        if i % spq == 0 {
            let x = col_x(i);
            ui.painter().rect_filled(cv.r(x - 31.0, y(124.0), x + 31.0, y(562.0)), 0.0, Color32::from_rgba_unmultiplied(232, 140, 100, 150));
        }
        text(ui, cv, col_x(i), y(135.0), &(i + 1).to_string(), 15.0, Color32::from_rgb(57, 43, 35), Align2::CENTER_CENTER);
    }

    let var_idx = shown_var;
    let solo_any = e.solo.iter().any(|&x| x);
    for (disp, &row) in EDIT_ORDER.iter().enumerate() {
        let cy = y(160.0 + 35.0 * disp as f32);
        // name + variation displays
        let nr = cv.r(44.0, cy - 13.0, 228.0, cy + 13.0);
        lcd(ui, cv, nr);
        let name = EDIT_NAMES[disp];
        ui.painter().text(cv.p(52.0, cy), Align2::LEFT_CENTER, name, cv.m(13.5), LCD_TEXT);
        if view.sel_row == row {
            ui.painter().rect_stroke(nr, 1.0 * s, Stroke::new(2.5 * s, Color32::from_rgb(255, 50, 50)), StrokeKind::Inside);
        }
        let rn = ui.interact(nr, Id::new(("name", row)), Sense::click());
        if rn.clicked() {
            view.sel_row = row;
            if row > 0 {
                e.hit(row - 1, 0.8);
            }
        }
        rn.context_menu(|ui| {
            let steps = &mut e.song.pattern.vars[var_idx].steps[row];
            if ui.button("Copy").clicked() {
                view.clip_row = Some(*steps);
                ui.close_menu();
            }
            if ui.add_enabled(view.clip_row.is_some(), egui::Button::new("Paste")).clicked() {
                if let Some(c) = view.clip_row {
                    *steps = c;
                }
                ui.close_menu();
            }
            if ui.button("Clear").clicked() {
                *steps = [Step::default(); 16];
                ui.close_menu();
            }
            if ui.button("Invert").clicked() {
                for st in steps.iter_mut() {
                    *st = if st.on { Step::default() } else { Step { on: true, ..Default::default() } };
                }
                ui.close_menu();
            }
            if ui.button("All").clicked() {
                for st in steps.iter_mut() {
                    if !st.on {
                        *st = Step { on: true, ..Default::default() };
                    }
                }
                ui.close_menu();
            }
        });
        let vr = cv.r(233.0, cy - 13.0, 355.0, cy + 13.0);
        lcd(ui, cv, vr);
        let vl = ((b'A' + if e.playing { e.cur_var } else { var_idx } as u8) as char).to_string();
        ui.painter().text(vr.center(), Align2::CENTER_CENTER, vl, cv.m(15.0), LCD_TEXT);

        if row > 0 {
            let i = row - 1;
            for (k, x) in [378.0f32, 407.0].iter().enumerate() {
                let br = cv.rc(*x, cy, 24.0, 26.0);
                let r = ui.interact(br, Id::new(("ms", row, k)), Sense::click());
                if r.clicked() {
                    if k == 0 {
                        e.mute[i] = !e.mute[i];
                    } else {
                        e.solo[i] = !e.solo[i];
                    }
                }
                let on = if k == 0 { e.mute[i] } else { e.solo[i] };
                black_button(ui, cv, br, if on { Some(if k == 0 { Color32::from_rgb(225, 225, 225) } else { Color32::from_rgb(240, 180, 40) }) } else { None }, r.is_pointer_button_down_on());
                text(ui, cv, *x, cy, if k == 0 { "M" } else { "S" }, 11.0, if on { INK } else { Color32::from_rgb(110, 110, 110) }, Align2::CENTER_CENTER);
            }
            // shuffle slider
            ui.painter().line_segment([cv.p(437.0, cy), cv.p(515.0, cy)], Stroke::new(3.0 * s, Color32::from_rgb(20, 20, 20)));
            ui.painter().circle_filled(cv.p(475.0, cy + 18.0), 1.5 * s, Color32::from_rgb(60, 60, 60));
            let sr = cv.r(437.0, cy - 12.0, 515.0, cy + 12.0);
            let rs = ui.interact(sr, Id::new(("shuf", row)), Sense::click_and_drag());
            if rs.dragged() || rs.clicked() {
                if let Some(pp) = rs.interact_pointer_pos() {
                    let v = ((pp.x - cv.p(441.0, 0.0).x) / (70.0 * s)).clamp(0.0, 1.0);
                    e.song.pattern.shuffle[i] = v;
                }
            }
            if rs.double_clicked() {
                e.song.pattern.shuffle[i] = 1.0;
            }
            let v = e.song.pattern.shuffle[i];
            rs.on_hover_text(format!("{} shuffle: {}%", SHORT_NAMES[i], (v * 100.0).round()));
            let hx = 441.0 + 70.0 * v;
            ui.painter().circle_filled(cv.p(hx + 1.0, cy + 2.0), 8.0 * s, Color32::from_black_alpha(60));
            ui.painter().circle_filled(cv.p(hx, cy), 8.0 * s, Color32::from_rgb(70, 70, 70));
            ui.painter().circle_filled(cv.p(hx, cy - 1.5), 5.5 * s, Color32::from_rgb(120, 120, 120));
        }

        // steps
        let last = e.song.pattern.vars[var_idx].last[row] as usize;
        let playing_here = e.playing && e.cur_var == var_idx;
        let audible = row == 0 || if solo_any { e.solo[row - 1] } else { !e.mute[row - 1] };
        for i in 0..16 {
            let rect = cv.rc(col_x(i), cy, 52.0, 26.0);
            let r = ui.interact(rect, Id::new(("es", row, i)), Sense::click());
            if r.clicked() {
                let pat = &mut e.song.pattern;
                if view.last_mode {
                    pat.vars[var_idx].last[row] = (i + 1) as u8;
                } else {
                    let st = &mut pat.vars[var_idx].steps[row][i];
                    let want = Step { on: true, weak: shift || view.weak_mode, flam: view.flam_mode, sub: if view.sub_mode { pat.sub_type.clamp(1, 3) } else { 0 } };
                    if st.on && *st == want {
                        *st = Step::default();
                    } else {
                        *st = want;
                    }
                }
            }
            if r.secondary_clicked() {
                let sub_type = e.song.pattern.sub_type;
                cycle_special(&mut e.song.pattern.vars[var_idx].steps[row][i], sub_type);
            }
            let st = e.song.pattern.vars[var_idx].steps[row][i];
            if r.hovered() {
                let mut tip = format!("{} STEP {}", EDIT_NAMES[disp], i + 1);
                if st.on && st.weak {
                    tip.push_str(" (WEAK)");
                }
                if st.on && st.flam {
                    tip.push_str(" FLAM");
                }
                if st.on && st.sub > 0 {
                    tip.push_str(&format!(" SUBSTEP{}", st.sub));
                }
                if i >= last {
                    tip.push_str("  — after LAST STEP");
                }
                r.clone().on_hover_text(tip);
            }
            let mut col = step_color(&st);
            if i >= last {
                col = if st.on { Color32::from_rgb(110, 100, 100) } else { Color32::from_rgb(92, 92, 90) };
            }
            if playing_here && e.row_step[row] == i as i32 && st.on && audible {
                col = Color32::from_rgb(250, 250, 250);
            }
            if view.last_mode && i + 1 == last && blink {
                col = Color32::from_rgb(175, 90, 235);
            }
            let lit = if col == Color32::from_rgb(12, 12, 12) { None } else { Some(col) };
            black_button(ui, cv, rect, lit, r.is_pointer_button_down_on());
            if st.on && st.flam && st.sub == 0 && i < last {
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "F", cv.f(11.0), Color32::from_black_alpha(160));
            } else if st.on && st.sub > 0 && i < last {
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, format!("×{}", st.sub + 1), cv.f(11.0), Color32::from_black_alpha(170));
            }
            if playing_here && e.row_step[row] == i as i32 && !st.on {
                ui.painter().rect_stroke(rect, 2.0 * s, Stroke::new(1.5 * s, Color32::from_rgb(200, 200, 200)), StrokeKind::Inside);
            }
        }
    }
}

fn draw_overlays(ctx: &egui::Context, e: &mut Engine, view: &mut View, info: &DrawInfo) {
    let title = match view.overlay {
        Overlay::List => "MEMORY SELECT",
        Overlay::Option => "OPTION",
        Overlay::Help => "HELP",
        Overlay::SubOut => "SUB OUTPUT",
        Overlay::Setup => "SETUP",
        Overlay::About => "ABOUT",
        Overlay::None => return,
    };
    let which = view.overlay;
    if which == Overlay::List {
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape)) && view.rename.is_empty() && view.bank_rename.is_empty();
        egui::Window::new(title)
            .id(Id::new("memory_select"))
            .title_bar(false)
            .resizable(false)
            .frame(egui::Frame::NONE.shadow(egui::epaint::Shadow { offset: [6, 10], blur: 24, spread: 0, color: Color32::from_black_alpha(140) }))
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                list_window(ui, e, view);
                // like the other windows, a click outside closes it
                let r = ui.min_rect();
                let press = ui.input(|i| if i.pointer.primary_clicked() { i.pointer.interact_pos() } else { None });
                if view.list_open && press.is_some_and(|p| !r.contains(p)) {
                    close = true;
                }
                view.list_open = true;
            });
        if close || view.overlay != Overlay::List {
            view.overlay = Overlay::None;
            view.list_open = false;
            view.rename.clear();
            view.bank_rename.clear();
        }
        return;
    }
    let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let (w, h) = match which {
        Overlay::Option => (560.0, option_height(view)),
        Overlay::Help => (1180.0, 780.0),
        Overlay::About => (980.0, 600.0),
        Overlay::SubOut => (1240.0, 330.0),
        _ => (980.0, 760.0),
    };
    let screen = ctx.screen_rect();
    let sc = view.last_scale.clamp(0.4, 1.2).min(screen.width() * 0.97 / w).min(screen.height() * 0.97 / h);
    // OPTION drops down under its button, the other windows open in the middle
    let size = Vec2::new(w * sc, h * sc);
    let pos = if which == Overlay::Option {
        let p = view.opt_anchor;
        Pos2::new(
            (p.x - size.x * 0.5).clamp(screen.min.x + 4.0, (screen.max.x - size.x - 4.0).max(screen.min.x)),
            (p.y + 6.0).min((screen.max.y - size.y - 4.0).max(screen.min.y)),
        )
    } else {
        Pos2::new(screen.center().x - size.x / 2.0, (screen.center().y - size.y / 2.0).max(screen.min.y + 4.0))
    };
    let mut close = esc;
    egui::Area::new(Id::new(("panel_window", title)))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::click());
            for k in 1..=8 {
                ui.painter().rect_filled(rect.translate(Vec2::new(k as f32 * 0.8, k as f32 * 1.6)), 4.0, Color32::from_black_alpha(14));
            }
            let cv = Cv { o: rect.min, s: sc };
            if panel_frame(ui, cv, w, h, title) {
                close = true;
            }
            match which {
                Overlay::Option => option_menu(ui, cv, w, e, view),
                Overlay::Help => help_window(ui, cv),
                Overlay::About => about_window(ui, cv, info),
                Overlay::SubOut => subout_window(ui, cv, e, info.plugin),
                Overlay::Setup => setup_window(ui, cv, e, info),
                _ => {}
            }
        });
    // a click outside closes the OPTION menu, like any menu
    if which == Overlay::Option && view.overlay == Overlay::Option && ctx.input(|i| i.pointer.any_pressed()) {
        if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
            let r = Rect::from_min_size(pos, size);
            let btn = Rect::from_center_size(view.opt_anchor - Vec2::new(0.0, 16.0 * sc), Vec2::splat(40.0 * sc));
            if !r.contains(p) && !btn.contains(p) {
                close = true;
            }
        }
    }
    if close && view.overlay == which {
        view.overlay = Overlay::None;
    }
}

/// Window body in the panel's style; returns true when its close button was clicked.
fn panel_frame(ui: &Ui, cv: Cv, w: f32, h: f32, title: &str) -> bool {
    vgrad(ui, cv.r(0.0, 0.0, w, h), BG_TOP, BG_BOT);
    hgrad(ui, cv.r(0.0, 0.0, 16.0, h), Color32::from_rgb(62, 70, 82), Color32::from_rgb(48, 55, 66));
    hgrad(ui, cv.r(w - 16.0, 0.0, w, h), Color32::from_rgb(48, 55, 66), Color32::from_rgb(34, 39, 48));
    ui.painter().rect_filled(cv.r(0.0, 0.0, w, 3.0), 0.0, Color32::BLACK);
    ui.painter().rect_filled(cv.r(0.0, h - 4.0, w, h), 0.0, Color32::from_rgb(30, 30, 30));
    round_grad(ui, cv.r(30.0, 14.0, w - 30.0, 40.0), 5.0 * cv.s, Color32::from_rgb(48, 64, 88), SLATE);
    bold(ui, cv, w / 2.0, 27.5, title, 18.0, ORANGE, Align2::CENTER_CENTER);
    close_button(ui, cv, cv.rc(w - 50.0, 27.0, 26.0, 18.0), title)
}

fn close_button(ui: &Ui, cv: Cv, x: Rect, id: &str) -> bool {
    let r = ui.interact(x, Id::new(("close", id)), Sense::click()).on_hover_text("Close (Esc)");
    black_button(ui, cv, x, if r.hovered() { Some(Color32::from_rgb(200, 40, 40)) } else { None }, r.is_pointer_button_down_on());
    let c = x.center();
    let d = 4.5 * cv.s;
    let st = Stroke::new(1.6 * cv.s, Color32::from_rgb(225, 225, 225));
    ui.painter().line_segment([c + Vec2::new(-d, -d), c + Vec2::new(d, d)], st);
    ui.painter().line_segment([c + Vec2::new(-d, d), c + Vec2::new(d, -d)], st);
    r.clicked()
}

fn section_bar(ui: &Ui, cv: Cv, x0: f32, x1: f32, y: f32, label: &str) {
    round_grad(ui, cv.r(x0, y, x1, y + 22.0), 4.0 * cv.s, Color32::from_rgb(48, 64, 88), SLATE);
    bold(ui, cv, x0 + 12.0, y + 11.5, label, 14.5, ORANGE, Align2::LEFT_CENTER);
}

fn led(ui: &Ui, cv: Cv, cx: f32, cy: f32, on: bool, col: Color32) {
    let s = cv.s;
    let r = cv.rc(cx, cy, 16.0, 9.0);
    if on {
        ui.painter().rect_filled(r.expand(3.0 * s), 3.0 * s, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 60));
    }
    ui.painter().rect_filled(r, 1.5 * s, if on { col } else { Color32::from_rgb(45, 40, 40) });
    ui.painter().rect_stroke(r, 1.5 * s, Stroke::new(1.0 * s, Color32::from_black_alpha(120)), StrokeKind::Outside);
}

/// A key or mouse action drawn as a dark key cap.
fn key_chip(ui: &Ui, cv: Cv, x: f32, y: f32, label: &str) {
    let s = cv.s;
    let g = ui.painter().layout_no_wrap(label.to_string(), cv.f(14.0), Color32::from_rgb(235, 235, 230));
    let wl = g.size().x / s + 18.0;
    let r = cv.r(x, y - 12.0, x + wl, y + 12.0);
    shadow(ui, r, s * 0.6);
    vgrad(ui, r, Color32::from_rgb(70, 70, 70), Color32::from_rgb(28, 28, 28));
    ui.painter().rect_stroke(r, 3.0 * s, Stroke::new(1.0 * s, Color32::from_rgb(15, 15, 15)), StrokeKind::Inside);
    let gy = g.size().y;
    ui.painter().galley(cv.p(x + 9.0, y) - Vec2::new(0.0, gy / 2.0), g, Color32::WHITE);
}

#[derive(Clone, Copy, PartialEq)]
enum OptRow {
    Section(&'static str),
    Item(u8),
    Status,
    TsvFile(usize),
}

fn option_rows(view: &View) -> Vec<OptRow> {
    use OptRow::*;
    let mut v = vec![
        Section("LAYOUT"),
        Item(0),
        Item(1),
        Section("IN YOUR DAW"),
        Item(11),
        Section("MIDI CONTROL"),
        Item(2),
        Item(3),
        Section("PATTERN EXPORT"),
        Item(4),
        Item(5),
        Section("PERFORMANCE"),
        Item(6),
        Section("OUTPUT & SETUP"),
        Item(7),
        Item(8),
        Section("BANK FILE"),
        Item(9),
        Item(10),
    ];
    for k in 0..view.tsv_files.len().min(6) {
        v.push(TsvFile(k));
    }
    v.push(Status);
    v
}

fn option_height(view: &View) -> f32 {
    let mut h = 56.0;
    for r in option_rows(view) {
        h += match r {
            OptRow::Section(_) => 30.0,
            OptRow::Item(_) | OptRow::TsvFile(_) => 32.0,
            OptRow::Status => 48.0,
        };
    }
    h + 10.0
}

fn option_menu(ui: &Ui, cv: Cv, w: f32, e: &mut Engine, view: &mut View) {
    let s = cv.s;
    let var = if view.follow && e.playing { e.cur_var } else { view.edit_var };
    let letter = (b'A' + var as u8) as char;
    let mut y = 52.0;
    for row in option_rows(view) {
        match row {
            OptRow::Section(name) => {
                section_bar(ui, cv, 30.0, w - 30.0, y + 4.0, name);
                y += 30.0;
            }
            OptRow::Item(k) => {
                // kind: 0 = action (small black button), 1 = setting (red LED), 2 = opens more (orange LED + arrow)
                let (label, kind): (String, u8) = match k {
                    0 => ("Original Layout".into(), 1),
                    1 => ("Compact Layout".into(), 1),
                    2 => ("Initialize MIDI Control Mapping".into(), 0),
                    3 => ("Clear MIDI Control Mapping".into(), 0),
                    4 => (format!("Export Pattern as MIDI  (variation {letter})"), 0),
                    5 => (format!("Export Pattern as Audio  (variation {letter})"), 0),
                    6 => ("Optimize for Lower CPU Usage".into(), 1),
                    7 => ("Sub Output…".into(), 2),
                    8 => ("Setup…".into(), 2),
                    9 => ("Export Bank TSV".into(), 0),
                    11 => ("Position Lock to DAW".into(), 1),
                    _ => ("Import Bank TSV…".into(), 2),
                };
                let checked = match k {
                    0 => !e.song.compact,
                    1 => e.song.compact,
                    6 => e.song.low_cpu,
                    11 => e.song.daw_lock,
                    10 => !view.tsv_files.is_empty(),
                    _ => false,
                };
                let rr = cv.r(34.0, y + 2.0, w - 34.0, y + 30.0);
                let r = ui.interact(rr, Id::new(("opt", k)), Sense::click());
                if r.hovered() {
                    ui.painter().rect_filled(rr, 3.0 * s, Color32::from_rgba_unmultiplied(234, 124, 66, 70));
                }
                let cy = y + 16.0;
                match kind {
                    1 => led(ui, cv, 56.0, cy, checked, Color32::from_rgb(240, 30, 30)),
                    2 => {
                        led(ui, cv, 56.0, cy, checked, Color32::from_rgb(240, 130, 20));
                        text(ui, cv, w - 52.0, cy, "▶", 11.0, Color32::from_rgb(90, 90, 90), Align2::CENTER_CENTER);
                    }
                    _ => {
                        let b = cv.rc(56.0, cy, 18.0, 14.0);
                        black_button(ui, cv, b, if r.is_pointer_button_down_on() { Some(Color32::from_rgb(240, 40, 40)) } else { None }, false);
                    }
                }
                text(ui, cv, 80.0, cy, &label, 16.5, INK, Align2::LEFT_CENTER);
                if r.clicked() {
                    match k {
                        0 => e.song.compact = false,
                        1 => e.song.compact = true,
                        2 => {
                            e.song.cc_map = default_cc_map();
                            view.status = Some("MIDI CONTROL MAPPING: DEFAULT".into());
                        }
                        3 => {
                            e.song.cc_map.clear();
                            view.status = Some("MIDI CONTROL MAPPING CLEARED".into());
                        }
                        4 | 5 => view.status = Some(crate::tools::export_variation(&e.song, var, k == 5).unwrap_or_else(|x| format!("EXPORT FAILED: {x}"))),
                        6 => e.song.low_cpu = !e.song.low_cpu,
                        11 => {
                            e.song.daw_lock = !e.song.daw_lock;
                            view.status = Some(if e.song.daw_lock { "PLAYS AND STOPS WITH THE DAW" } else { "FREE: USE START / STOP AND TEMPO" }.into());
                        }
                        7 => view.overlay = Overlay::SubOut,
                        8 => view.overlay = Overlay::Setup,
                        9 => {
                            let b = e.song.bank.min(e.song.banks.len() - 1);
                            let dir = crate::tools::exports_folder();
                            let _ = std::fs::create_dir_all(&dir);
                            let name: String = e.song.banks[b].name.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
                            let p = dir.join(format!("{name}.tsv"));
                            view.status = Some(match std::fs::write(&p, crate::tools::bank_to_tsv(&e.song.banks[b])) {
                                Ok(_) => format!("SAVED {}", p.display()),
                                Err(x) => format!("EXPORT FAILED: {x}"),
                            });
                        }
                        _ => {
                            if view.tsv_files.is_empty() {
                                let dir = crate::tools::exports_folder();
                                let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
                                    .map(|d| d.filter_map(|x| x.ok().map(|x| x.path())).filter(|p| p.extension().map(|x| x == "tsv").unwrap_or(false)).collect())
                                    .unwrap_or_default();
                                files.sort();
                                if files.is_empty() {
                                    view.status = Some(format!("NO .TSV FILES IN {}", dir.display()));
                                }
                                view.tsv_files = files;
                            } else {
                                view.tsv_files.clear();
                            }
                        }
                    }
                }
                y += 32.0;
            }
            OptRow::TsvFile(k) => {
                let rr = cv.r(80.0, y + 3.0, w - 40.0, y + 29.0);
                lcd(ui, cv, rr);
                let name = view.tsv_files[k].file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                ui.painter().text(cv.p(90.0, y + 16.0), Align2::LEFT_CENTER, name, cv.m(14.0), LCD_TEXT);
                if ui.interact(rr, Id::new(("tsv", k)), Sense::click()).clicked() {
                    let f = view.tsv_files[k].clone();
                    match std::fs::read_to_string(&f).ok().and_then(|t| crate::tools::bank_from_tsv(&t)) {
                        Some(bank) => {
                            e.song.banks.push(bank);
                            e.song.bank = e.song.banks.len() - 1;
                            view.status = Some("BANK IMPORTED, SEE LIST".into());
                        }
                        None => view.status = Some("NOT A LINUX-9009 BANK FILE".into()),
                    }
                    view.tsv_files.clear();
                }
                y += 32.0;
            }
            OptRow::Status => {
                let rr = cv.r(34.0, y + 10.0, w - 34.0, y + 40.0);
                lcd(ui, cv, rr);
                let msg = view.status.clone().unwrap_or_else(|| match e.midi_learn {
                    Some(p) => format!("LEARN: MOVE A MIDI CONTROL FOR {}", param_label(p)),
                    None => format!("{} MIDI CC ASSIGNED", e.song.cc_map.len()),
                });
                let msg: String = msg.to_uppercase().chars().take(58).collect();
                ui.painter().text(cv.p(44.0, y + 25.0), Align2::LEFT_CENTER, msg, cv.m(12.5), LCD_TEXT);
                y += 48.0;
            }
        }
    }
}

fn help_window(ui: &Ui, cv: Cv) {
    let cols: [(&str, &[(&str, &str)]); 6] = [
        ("PLAYING", &[("Space", "Start / stop"), ("START / STOP", "Start / stop the pattern"), ("A – H", "Variation to play"), ("Shift + A – H", "Play several variations in a row"), ("Pads", "Play a sound, pick it for the 16 keys")]),
        ("KNOBS", &[("Drag", "Change the value"), ("Shift + drag", "Fine adjustment"), ("Wheel", "Step the value"), ("Double-click", "Back to the default"), ("Right-click", "Learn / forget MIDI CC")]),
        ("STEP INPUT", &[("Click", "Step on / off"), ("Shift + click", "Weak beat"), ("Right-click", "Flam ↔ sub step"), ("TOTAL ACCENT", "Accent row on the 16 keys")]),
        ("EDIT WINDOW", &[("EDIT", "Open / close the edit window"), ("LAST STEP + key", "Length of one instrument"), ("Right-click name", "Copy, Paste, Clear, Invert, All"), ("Right-click A – H", "Copy, Paste, Clear, Swap"), ("TYPE", "Flam spacing / sub step kind")]),
        ("MEMORY", &[("LIST", "Memory Select window"), ("◀  ▶", "Previous / next pattern or kit"), ("WRITE", "Save the pattern or kit"), ("Double-click", "Read a memory")]),
        ("WINDOW", &[("Tempo display", "Drag or wheel, double-click = 125"), ("Window corner", "Drag to zoom the panel"), ("PANEL", "GAIN and PAN knobs"), ("Esc", "Close this window")]),
    ];
    for (k, (title, items)) in cols.iter().enumerate() {
        let col = k % 2;
        let row = k / 2;
        let x0 = 40.0 + col as f32 * 560.0;
        let x1 = x0 + 540.0;
        let y0 = 62.0 + row as f32 * 236.0;
        section_bar(ui, cv, x0, x1, y0, title);
        ui.painter().line_segment([cv.p(x0 + 1.0, y0 + 22.0), cv.p(x0 + 1.0, y0 + 222.0)], Stroke::new(2.0 * cv.s, SLATE));
        for (j, (key, what)) in items.iter().enumerate() {
            let y = y0 + 48.0 + j as f32 * 36.0;
            key_chip(ui, cv, x0 + 14.0, y, key);
            text(ui, cv, x0 + 220.0, y, what, 16.0, INK, Align2::LEFT_CENTER);
        }
    }
}

fn about_window(ui: &Ui, cv: Cv, info: &DrawInfo) {
    let title = Color32::from_rgb(34, 48, 68);
    bold(ui, cv, 70.0, 108.0, "LINUX", 58.0, ORANGE, Align2::LEFT_CENTER);
    heavy(ui, cv, 300.0, 108.0, "9009", 76.0, title, Align2::LEFT_CENTER);
    spaced(ui, cv, 910.0, 116.0, "DRUM MACHINE", 26.0, 25.0, title);
    let d = cv.r(70.0, 160.0, 910.0, 196.0);
    lcd(ui, cv, d);
    ui.painter().text(cv.p(84.0, 178.0), Align2::LEFT_CENTER, format!("VERSION {}   ·   OPEN-SOURCE DRUM MACHINE", env!("CARGO_PKG_VERSION")), cv.m(15.0), LCD_TEXT);
    section_bar(ui, cv, 70.0, 910.0, 222.0, "INSIDE");
    let lines = [
        "11 instruments: bass drum, snare, three toms, rim shot, hand clap, two hi-hats, crash and ride",
        "8 variations per pattern · 128 patterns and 128 kits per bank · as many banks as you like",
        "Analogue voices simulated part by part, checked against measurements of real hardware",
        "Accent, weak beats, flam, sub steps, last step per instrument, shuffle, MIDI in and MIDI learn",
    ];
    for (k, l) in lines.iter().enumerate() {
        led(ui, cv, 86.0, 266.0 + k as f32 * 32.0, true, Color32::from_rgb(240, 30, 30));
        text(ui, cv, 104.0, 266.0 + k as f32 * 32.0, l, 15.5, INK, Align2::LEFT_CENTER);
    }
    section_bar(ui, cv, 70.0, 910.0, 404.0, "CREDITS");
    text(ui, cv, 86.0, 438.0, "Hats and cymbals: recordings of a real TR-909 from AudioRealism's free sample pack.", 15.0, INK, Align2::LEFT_CENTER);
    text(ui, cv, 86.0, 461.0, "Bold type: Liberation Sans, by Red Hat and Google, under the SIL Open Font License 1.1.", 15.0, INK, Align2::LEFT_CENTER);
    text(ui, cv, 86.0, 484.0, "Independent software, not affiliated with or endorsed by Roland Corporation.", 15.0, INK, Align2::LEFT_CENTER);
    let st = cv.r(70.0, 510.0, 910.0, 546.0);
    lcd(ui, cv, st);
    let snd = if info.plugin { "VST3 / CLAP PLUG-IN" } else { info.sound.unwrap_or("NO SOUND DEVICE") };
    ui.painter().text(cv.p(84.0, 528.0), Align2::LEFT_CENTER, format!("AUDIO: {}   ·   MIDI IN: {}", snd.to_uppercase(), if info.midi { "ON" } else { "OFF" }), cv.m(14.0), LCD_TEXT);
}

fn subout_window(ui: &Ui, cv: Cv, e: &mut Engine, plugin: bool) {
    let what = if plugin {
        "Instruments set to SUB leave the main mix and play on their own DAW output (Sub 1–11); exported audio gets one WAV each."
    } else {
        "Instruments set to SUB leave the main mix and get their own WAV file when you export audio."
    };
    text(ui, cv, 60.0, 70.0, what, 15.5, INK, Align2::LEFT_CENTER);
    for i in 0..NI {
        let x = 90.0 + i as f32 * 106.0;
        let on = e.song.sub_out[i];
        if i > 0 {
            let lx = x - 53.0;
            ui.painter().line_segment([cv.p(lx, 96.0), cv.p(lx, 244.0)], Stroke::new(1.5 * cv.s, Color32::from_rgb(170, 172, 166)));
        }
        text(ui, cv, x, 108.0, SHORT_NAMES[i], 16.0, INK, Align2::CENTER_CENTER);
        led(ui, cv, x, 130.0, on, Color32::from_rgb(240, 30, 30));
        let b = cv.rc(x, 172.0, 48.0, 48.0);
        let r = ui.interact(b, Id::new(("subout", i)), Sense::click());
        black_button(ui, cv, b, if on { Some(Color32::from_rgb(0, 172, 182)) } else { None }, r.is_pointer_button_down_on());
        if r.clicked() {
            e.song.sub_out[i] = !on;
        }
        let d = cv.rc(x, 226.0, 84.0, 26.0);
        lcd(ui, cv, d);
        ui.painter().text(d.center(), Align2::CENTER_CENTER, if on { format!("SUB {}", i + 1) } else { "MIX".into() }, cv.m(13.0), LCD_TEXT);
    }
    let all = cv.rc(1110.0, 288.0, 60.0, 22.0);
    let r = ui.interact(all, Id::new("subout_clear"), Sense::click());
    black_button(ui, cv, all, None, r.is_pointer_button_down_on());
    text(ui, cv, 1068.0, 288.0, "ALL TO MIX", 14.0, INK, Align2::RIGHT_CENTER);
    if r.clicked() {
        e.song.sub_out = [false; NI];
    }
}

fn setup_window(ui: &Ui, cv: Cv, e: &mut Engine, info: &DrawInfo) {
    let bar = |ui: &Ui, y: f32, caption: &str, value: &str| {
        text(ui, cv, 60.0, y, caption, 15.5, INK, Align2::LEFT_CENTER);
        let r = cv.r(300.0, y - 20.0, 920.0, y + 20.0);
        shadow(ui, r, cv.s);
        vgrad(ui, r, Color32::from_rgb(88, 88, 88), Color32::from_rgb(46, 46, 46));
        ui.painter().rect_stroke(r, 6.0 * cv.s, Stroke::new(1.0 * cv.s, Color32::from_rgb(25, 25, 25)), StrokeKind::Inside);
        ui.painter().text(cv.p(320.0, y), Align2::LEFT_CENTER, value, cv.f(16.0), Color32::from_rgb(235, 235, 230));
    };
    section_bar(ui, cv, 40.0, 940.0, 60.0, "AUDIO");
    if info.plugin {
        bar(ui, 120.0, "AUDIO OUTPUT", "The DAW · main mix + 11 stereo sub outputs");
        bar(ui, 172.0, "SAMPLE RATE", &format!("{:.0} Hz (set by the DAW)", e.sr));
    } else {
        bar(ui, 120.0, "AUDIO OUTPUT", info.sound.unwrap_or("No sound device found"));
        bar(ui, 172.0, "SAMPLE RATE", "48000 Hz · stereo");
    }
    section_bar(ui, cv, 40.0, 940.0, 214.0, "MIDI");
    bar(ui, 274.0, "MIDI INPUT", if info.plugin { if e.song.daw_lock { "The DAW track · the pattern follows the DAW's tempo and bars" } else { "The DAW track · the pattern runs on its own (Position Lock is off)" } } else if info.midi { "All MIDI devices (connected automatically)" } else { "Not available" });
    bar(ui, 326.0, "CONTROL CHANGE", &format!("{} knobs assigned · right-click a knob to learn", e.song.cc_map.len()));
    let notes = cv.r(60.0, 362.0, 920.0, 476.0);
    lcd(ui, cv, notes);
    let lines = [
        "NOTE 24-31  VARIATION A-H     32 START     33 STOP",
        "35/36 BD   37 RS   38/40 SD   39 CP   41/43 LT   42/44 CH",
        "45/47 MT   46 OH   48/50 HT   49 CRASH   51 RIDE",
    ];
    for (k, l) in lines.iter().enumerate() {
        ui.painter().text(cv.p(76.0, 386.0 + k as f32 * 34.0), Align2::LEFT_CENTER, l, cv.m(14.0), LCD_TEXT);
    }
    section_bar(ui, cv, 40.0, 940.0, 500.0, "MOUSE");
    let yy = 566.0;
    text(ui, cv, 60.0, yy, "FLIP SCROLL DIRECTION", 15.5, INK, Align2::LEFT_CENTER);
    let b = cv.rc(326.0, yy, 44.0, 26.0);
    let r = ui.interact(b, Id::new("flip_wheel"), Sense::click());
    black_button(ui, cv, b, if e.song.invert_wheel { Some(Color32::from_rgb(0, 172, 182)) } else { None }, r.is_pointer_button_down_on());
    if r.clicked() {
        e.song.invert_wheel = !e.song.invert_wheel;
    }
    let d = cv.r(362.0, yy - 13.0, 430.0, yy + 13.0);
    lcd(ui, cv, d);
    ui.painter().text(d.center(), Align2::CENTER_CENTER, if e.song.invert_wheel { "ON" } else { "OFF" }, cv.m(14.0), LCD_TEXT);
    text(ui, cv, 456.0, yy, "Inverts the mouse wheel on knobs and the tempo display", 14.5, Color32::from_rgb(80, 80, 80), Align2::LEFT_CENTER);

    section_bar(ui, cv, 40.0, 940.0, 610.0, "VOICE MODEL");
    let y2 = 668.0;
    text(ui, cv, 60.0, y2, "ANALOGUE VOICES", 15.5, INK, Align2::LEFT_CENTER);
    let b = cv.rc(326.0, y2, 44.0, 26.0);
    let r = ui.interact(b, Id::new("hw_voicing"), Sense::click());
    let hw = e.song.hardware_voicing;
    let cir = hw && e.song.circuit_voicing;
    black_button(ui, cv, b, if hw { Some(Color32::from_rgb(0, 172, 182)) } else { None }, r.is_pointer_button_down_on());
    if r.clicked() {
        // CIRCUIT -> MEASURED -> PLUG-IN -> CIRCUIT
        if cir {
            e.song.circuit_voicing = false;
        } else if hw {
            e.song.hardware_voicing = false;
        } else {
            e.song.hardware_voicing = true;
            e.song.circuit_voicing = true;
        }
    }
    let d = cv.r(362.0, y2 - 13.0, 470.0, y2 + 13.0);
    lcd(ui, cv, d);
    ui.painter().text(d.center(), Align2::CENTER_CENTER, if cir { "CIRCUIT" } else if hw { "MEASURED" } else { "PLUG-IN" }, cv.m(13.0), LCD_TEXT);
    let what = if cir {
        "Simulated part by part from the original circuit diagram"
    } else if hw {
        "Measured curves of real hardware played back"
    } else {
        "The first versions' drum sound (1.0 - 1.1)"
    };
    text(ui, cv, 496.0, y2, what, 14.5, Color32::from_rgb(80, 80, 80), Align2::LEFT_CENTER);
    text(ui, cv, 60.0, y2 + 40.0, "Click to switch: CIRCUIT (default), MEASURED (1.2-1.3 sound), PLUG-IN (1.0-1.1 sound). Hats and cymbals: see ABOUT.", 13.0, Color32::from_rgb(80, 80, 80), Align2::LEFT_CENTER);
}

fn grey_button(ui: &Ui, cv: Cv, rect: Rect, pressed: bool) {
    let s = cv.s;
    if !pressed {
        shadow(ui, rect, s);
    }
    let r = if pressed { rect.translate(Vec2::new(0.0, 1.0 * s)) } else { rect };
    let hov = hover_amt(ui, rect);
    round_grad(ui, r, 4.0 * s, mix(Color32::from_rgb(186, 188, 192), Color32::WHITE, 0.3 * hov), Color32::from_rgb(136, 138, 142));
    ui.painter().rect_stroke(r, 4.0 * s, Stroke::new(1.0 * s, Color32::from_rgb(70, 72, 76)), StrokeKind::Inside);
}

/// MEMORY SELECT, laid out like the original's window (BANK column, PATTERN / KIT tabs,
/// 4 × 32 memories, WRITE / RENAME / READ, and the "i" shortcut help).
fn list_window(ui: &mut Ui, e: &mut Engine, view: &mut View) {
    let screen = ui.ctx().screen_rect();
    let sc = (0.72f32).min((screen.height() - 16.0) / 1060.0).min((screen.width() - 16.0) / 1328.0).max(0.3);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1328.0 * sc, 1060.0 * sc), Sense::hover());
    let cv = Cv { o: rect.min, s: sc };
    let s = sc;
    vgrad(ui, rect, BG_TOP, BG_BOT);
    hgrad(ui, cv.r(0.0, 0.0, 22.0, 1060.0), Color32::from_rgb(62, 70, 82), Color32::from_rgb(48, 55, 66));
    hgrad(ui, cv.r(1306.0, 0.0, 1328.0, 1060.0), Color32::from_rgb(48, 55, 66), Color32::from_rgb(34, 39, 48));
    ui.painter().rect_filled(cv.r(0.0, 0.0, 1328.0, 3.0), 0.0, Color32::BLACK);
    let nb = e.song.banks.len();
    e.song.bank = e.song.bank.min(nb - 1);
    let b = e.song.bank;
    let now_t = ui.input(|i| i.time);

    // ---- BANK column ----
    ui.painter().rect_filled(cv.r(36.0, 16.0, 260.0, 38.0), 0.0, SLATE);
    bold(ui, cv, 148.0, 27.5, "BANK", 16.0, ORANGE, Align2::CENTER_CENTER);
    ui.painter().line_segment([cv.p(34.0, 40.0), cv.p(34.0, 262.0)], Stroke::new(2.0 * s, SLATE));
    let bank_r = cv.r(43.0, 51.0, 256.0, 79.0);
    lcd(ui, cv, bank_r);
    let left = cv.r(43.0, 51.0, 56.0, 79.0);
    let up = cv.r(226.0, 51.0, 256.0, 65.0);
    let down = cv.r(226.0, 65.0, 256.0, 79.0);
    for (r, tri) in [(left, "▶"), (up, "▲"), (down, "▼")] {
        ui.painter().rect_filled(r, 2.0 * s, Color32::from_rgb(150, 150, 150));
        ui.painter().text(r.center(), Align2::CENTER_CENTER, tri, cv.f(10.0), Color32::from_rgb(30, 30, 30));
    }
    if ui.interact(up, Id::new("bk_up"), Sense::click()).clicked() {
        e.song.bank = (b + nb - 1) % nb;
    }
    if ui.interact(down, Id::new("bk_dn"), Sense::click()).clicked() || ui.interact(left, Id::new("bk_l"), Sense::click()).clicked() {
        e.song.bank = (b + 1) % nb;
    }
    let b = e.song.bank;
    let rb = ui.interact(cv.r(56.0, 51.0, 226.0, 79.0), Id::new("bk_name"), Sense::click());
    if rb.double_clicked() {
        view.bank_rename = e.song.banks[b].name.clone();
    }
    if !view.bank_rename.is_empty() {
        let resp = ui.put(cv.r(58.0, 53.0, 224.0, 77.0), egui::TextEdit::singleline(&mut view.bank_rename).font(cv.m(15.0)));
        resp.request_focus();
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let n = view.bank_rename.trim().to_uppercase();
            if !n.is_empty() {
                e.song.banks[b].name = n;
            }
            view.bank_rename.clear();
        } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            view.bank_rename.clear();
        }
    } else {
        ui.painter().text(cv.p(62.0, 65.0), Align2::LEFT_CENTER, &e.song.banks[b].name, cv.m(15.0), LCD_TEXT);
    }
    rb.on_hover_text("Double-click to rename the bank");
    let mut load_clicked = false;
    for (k, (lbl, x0, y0)) in [("NEW", 45.0, 114.0), ("DELETE", 153.0, 114.0), ("LOAD", 45.0, 201.0), ("SAVE", 153.0, 201.0)].iter().enumerate() {
        orange_label(ui, cv, *x0, *y0, x0 + 102.0, y0 + 22.0);
        text(ui, cv, x0 + 51.0, y0 + 11.5, lbl, 16.0, Color32::from_rgb(40, 20, 10), Align2::CENTER_CENTER);
        let br = cv.rc(x0 + 51.0, y0 + 47.0, 30.0, 30.0);
        let r = ui.interact(br, Id::new(("bkbtn", k)), Sense::click());
        grey_button(ui, cv, br, r.is_pointer_button_down_on());
        if r.clicked() {
            match k {
                0 => {
                    e.song.banks.push(Bank::empty(&format!("BANK {}", nb + 1)));
                    e.song.bank = e.song.banks.len() - 1;
                }
                1 => {
                    if nb > 1 {
                        e.song.banks.remove(b);
                        e.song.bank = b.saturating_sub(1);
                    } else {
                        view.message = Some(("KEEP ONE BANK".into(), now_t + 1.5));
                    }
                }
                2 => load_clicked = true,
                _ => {
                    let folder = banks_folder();
                    let _ = std::fs::create_dir_all(&folder);
                    let safe: String = e.song.banks[b].name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect();
                    let path = folder.join(format!("{safe}.json"));
                    let ok = serde_json::to_string(&e.song.banks[b]).ok().map(|t| std::fs::write(&path, t).is_ok()).unwrap_or(false);
                    view.message = Some((if ok { "BANK SAVED".into() } else { "SAVE FAILED".into() }, now_t + 2.0));
                    view.status = Some(format!("{}", path.display()));
                }
            }
        }
    }
    if load_clicked {
        view.load_files = std::fs::read_dir(banks_folder())
            .map(|d| d.filter_map(|x| x.ok().map(|x| x.path())).filter(|p| p.extension().map(|x| x == "json").unwrap_or(false)).collect())
            .unwrap_or_default();
        view.load_files.sort();
        if view.load_files.is_empty() {
            view.message = Some(("NO BANK FILES".into(), now_t + 2.0));
        }
    }
    // bank files to load
    let mut chosen = None;
    for (k, f) in view.load_files.iter().enumerate().take(8) {
        let r = cv.r(43.0, 290.0 + k as f32 * 30.0, 256.0, 316.0 + k as f32 * 30.0);
        lcd(ui, cv, r);
        let name = f.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        ui.painter().text(cv.p(50.0, 303.0 + k as f32 * 30.0), Align2::LEFT_CENTER, name, cv.m(13.0), LCD_TEXT);
        if ui.interact(r, Id::new(("bkfile", k)), Sense::click()).clicked() {
            chosen = Some(f.clone());
        }
    }
    if let Some(p) = chosen {
        if let Some(bank) = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<Bank>(&t).ok()) {
            e.song.banks.push(bank);
            e.song.bank = e.song.banks.len() - 1;
        }
        view.load_files.clear();
    }
    if let Some((m, until)) = &view.message {
        if *until > now_t {
            text(ui, cv, 148.0, 270.0, m, 14.0, Color32::from_rgb(190, 40, 30), Align2::CENTER_CENTER);
        }
    }
    let b = e.song.bank;

    // ---- PATTERN / KIT tabs ----
    for (k, (x0, x1, lbl)) in [(267.0, 778.0, "PATTERN"), (783.0, 1252.0, "KIT")].iter().enumerate() {
        let active = (k == 1) == view.list_kit;
        let r = cv.r(*x0, 16.0, *x1, 38.0);
        ui.painter().rect_filled(r, 0.0, if active { SLATE } else { Color32::from_rgb(200, 202, 197) });
        bold(ui, cv, (x0 + x1) / 2.0, 27.5, lbl, 16.0, if active { ORANGE } else { Color32::from_rgb(150, 150, 150) }, Align2::CENTER_CENTER);
        if ui.interact(r, Id::new(("tab", k)), Sense::click()).clicked() {
            view.list_kit = k == 1;
            view.list_sel = if view.list_kit { e.song.kit_slot } else { e.song.pat_slot };
        }
    }
    if close_button(ui, cv, cv.r(1258.0, 13.0, 1298.0, 38.0), "memory") {
        view.overlay = Overlay::None;
    }
    ui.painter().rect_stroke(cv.r(264.0, 40.0, 1298.0, 1042.0), 0.0, Stroke::new(2.0 * s, SLATE), StrokeKind::Middle);
    // ---- 4 × 32 memories ----
    let grid = cv.r(272.0, 48.0, 1290.0, 975.0);
    ui.painter().rect_filled(grid, 0.0, Color32::from_rgb(20, 0, 0));
    let cw = (1290.0 - 272.0) / 4.0;
    let rh = (975.0 - 48.0) / 32.0;
    let mut read = false;
    for col in 0..4 {
        for row in 0..32 {
            let i = col * 32 + row;
            let x0 = 272.0 + col as f32 * cw;
            let y0 = 48.0 + row as f32 * rh;
            let cell = cv.r(x0 + 1.0, y0 + 1.0, x0 + cw - 1.0, y0 + rh - 1.0);
            let sel = view.list_sel == i;
            let loaded = if view.list_kit { e.song.kit_slot == i } else { e.song.pat_slot == i };
            ui.painter().rect_filled(cell, 0.0, if sel { Color32::from_rgb(150, 24, 18) } else { LCD });
            let name = if view.list_kit { &e.song.banks[b].kits[i].name } else { &e.song.banks[b].patterns[i].name };
            let col_t = if sel { Color32::from_rgb(255, 230, 210) } else if loaded { Color32::from_rgb(255, 150, 90) } else { LCD_TEXT };
            ui.painter().text(cv.p(x0 + 10.0, y0 + rh / 2.0), Align2::LEFT_CENTER, format!("{:03} {}", i + 1, name), cv.m(15.0), col_t);
            let r = ui.interact(cell, Id::new(("mem", i)), Sense::click());
            if r.clicked() {
                view.list_sel = i;
                view.rename.clear();
            }
            if r.double_clicked() {
                view.list_sel = i;
                read = true;
            }
        }
    }
    let i = view.list_sel.min(NSLOTS - 1);
    // rename field over the selected memory
    if !view.rename.is_empty() {
        let col = i / 32;
        let row = i % 32;
        let x0 = 272.0 + col as f32 * cw;
        let y0 = 48.0 + row as f32 * rh;
        let resp = ui.put(cv.r(x0 + 50.0, y0 + 1.0, x0 + cw - 2.0, y0 + rh - 1.0), egui::TextEdit::singleline(&mut view.rename).font(cv.m(14.0)).char_limit(16));
        resp.request_focus();
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let n: String = view.rename.trim().to_uppercase().chars().take(16).collect();
            if !n.is_empty() {
                if view.list_kit {
                    e.song.banks[b].kits[i].name = n.clone();
                    if e.song.kit_slot == i {
                        e.song.kit.name = n;
                    }
                } else {
                    e.song.banks[b].patterns[i].name = n.clone();
                    if e.song.pat_slot == i {
                        e.song.pattern.name = n;
                    }
                }
            }
            view.rename.clear();
        } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            view.rename.clear();
        }
    } else if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !ui.ctx().wants_keyboard_input() {
        read = true;
    }
    // ---- WRITE / RENAME / READ ----
    for (k, (x, lbl)) in [(1071.0, "WRITE"), (1158.0, "RENAME"), (1245.0, "READ")].iter().enumerate() {
        text(ui, cv, *x, 990.0, lbl, 16.0, INK, Align2::CENTER_CENTER);
        let br = cv.rc(*x, 1018.0, 30.0, 30.0);
        let r = ui.interact(br, Id::new(("memb", k)), Sense::click());
        grey_button(ui, cv, br, r.is_pointer_button_down_on());
        if r.clicked() {
            match k {
                0 => {
                    if view.list_kit {
                        e.song.banks[b].kits[i] = e.song.kit.clone();
                        e.song.kit_slot = i;
                    } else {
                        e.song.banks[b].patterns[i] = e.song.pattern_to_write();
                        e.song.pat_slot = i;
                    }
                    view.message = Some((format!("{:03} WRITTEN", i + 1), now_t + 1.5));
                }
                1 => {
                    view.rename = if view.list_kit { e.song.banks[b].kits[i].name.clone() } else { e.song.banks[b].patterns[i].name.clone() };
                    if view.rename.is_empty() {
                        view.rename = " ".into();
                    }
                }
                _ => read = true,
            }
        }
    }
    if read {
        if view.list_kit {
            e.song.kit = e.song.banks[b].kits[i].clone();
            e.song.kit_slot = i;
        } else {
            let p = e.song.banks[b].patterns[i].clone();
            e.song.take_pattern(p);
            e.song.pat_slot = i;
        }
        // loaded: back to the panel
        view.overlay = Overlay::None;
    }
    // ---- "i": shortcuts ----
    let info_r = cv.rc(134.0, 1010.0, 32.0, 32.0);
    ui.painter().circle_filled(info_r.center(), 14.0 * s, Color32::from_rgb(44, 60, 82));
    ui.painter().text(info_r.center(), Align2::CENTER_CENTER, "i", cv.f(20.0), Color32::WHITE);
    if ui.interact(info_r, Id::new("mem_info"), Sense::hover()).hovered() {
        let hr = cv.r(18.0, 502.0, 438.0, 994.0);
        ui.painter().rect_filled(hr, 6.0 * s, Color32::from_black_alpha(176));
        let lines = [
            "SHORTCUTS",
            "",
            "Click: select a memory",
            "Double-click / Enter: READ",
            "Esc / ✕: back to the panel",
            "WRITE: save the edited",
            "  pattern or kit here",
            "RENAME: type, then Enter",
            "Bank name: double-click",
            "  to rename the bank",
            "▲ ▼: previous / next bank",
            "NEW / DELETE: add or",
            "  remove a bank",
            "SAVE / LOAD: bank files in",
            if cfg!(windows) { "  LINUX-9009 Banks folder" } else { "  ~/LINUX-9009 Banks" },
        ];
        for (k, l) in lines.iter().enumerate() {
            ui.painter().text(cv.p(34.0, 526.0 + k as f32 * 30.0), Align2::LEFT_CENTER, l, cv.f(20.0), Color32::from_rgb(176, 176, 176));
        }
    }
}
