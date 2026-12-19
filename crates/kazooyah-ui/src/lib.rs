//! Rune GPU-rendered UI for Kazooyah ("Midnight Jazz Lounge" — Direction D).

#![forbid(unsafe_code)]

mod assets;
mod keyboard;
mod theme;
mod widgets;

use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::Arc;

use kazooyah_dsp::{
    MeterSnapshot, MeterState, NoteEvent, PRESETS, ParamId, ParamState, UiEventQueue,
};
use rune::{
    AppSpec, Color, Cursor, Cx, El, Key, KeyEvent, LineCap, Live, Path, Shadow, Shape, Spring,
    SurfaceFit, Tx, canvas, col, el, row, text,
};

use crate::assets::UiAssets;
use crate::keyboard::{key_char_to_semitone, keybed_rail, keyboard_bed};
pub use crate::theme::{WINDOW_HEIGHT, WINDOW_WIDTH};
use crate::theme::*;
use crate::widgets::{
    KnobSpec, brass_knob, brass_screw, delay_enable_pill, filter_response_curve,
    head_mode_selector, signal_arrow, sync_division_pill, voice_mode_toggle,
};

/// Parameter automation gesture emitted to a plugin host or standalone bridge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamGesture {
    Begin(ParamId),
    Change(ParamId, f32),
    End(ParamId),
}

/// Optional host callback invoked when the user manipulates controls or loads a preset.
pub type ParamCallback = Arc<dyn Fn(ParamGesture) + Send + Sync>;

/// Live-bound values updated inside [`poll_state`] without rebuilding the entire UI tree.
struct LiveMeters {
    kazoo_jitter: Live<[f32; 2]>,
    kazoo_tilt: Live<f32>,
    kazoo_shimmer: Live<f32>,
    fuzz_opacity: Live<f32>,
    fuzz_halo: Live<f32>,
    reel_angle: Live<f32>,
    vu_angle: Live<f32>,
}

impl LiveMeters {
    fn new() -> Self {
        Self {
            kazoo_jitter: Live::new([0.0, 0.0]),
            kazoo_tilt: Live::new(0.0),
            kazoo_shimmer: Live::new(0.0),
            fuzz_opacity: Live::new(0.22),
            fuzz_halo: Live::new(0.08),
            reel_angle: Live::new(0.0),
            vu_angle: Live::new(vu_level_to_angle(0.0)),
        }
    }
}

/// Complete UI state for Kazooyah's Rune view.
pub struct KazooyahUiState {
    pub params: Arc<ParamState>,
    pub meters: Arc<MeterState>,
    pub ui_events: Arc<UiEventQueue>,
    pub on_param: Option<ParamCallback>,
    pub(crate) assets: UiAssets,
    live: LiveMeters,

    pub preset_index: usize,
    pub preset_menu_open: bool,
    pub show_trim: bool,
    pub show_key_legends: bool,
    pub base_note: u8,

    pub(crate) hovered_param: Option<ParamId>,
    pub(crate) dragging_param: Option<ParamId>,
    pub(crate) mouse_note: Option<u8>,
    held_keys: HashMap<char, u8>,

    /// Optional synthetic snapshot overlay used by scenes and visual regression tests.
    meter_override: Option<MeterSnapshot>,
    current_meters: MeterSnapshot,

    reel_angle_rad: f32,
    reel_speed_smooth: f32,
    phase_secs: f64,
    last_time_secs: Option<f64>,
    last_active_notes: [u64; 2],
    last_active_voices: u8,
}

impl KazooyahUiState {
    /// Applies a factory preset by index and notifies the host callback for every parameter.
    pub fn apply_preset(&mut self, index: usize) {
        let idx = index % PRESETS.len();
        self.preset_index = idx;
        for &(id, plain) in PRESETS[idx].values {
            let norm = id.normalize(plain);
            self.emit_param_gesture_begin(id);
            self.set_param_normalized(id, norm);
            self.emit_param_gesture_end(id);
        }
    }

    /// Sets the visible UI scene for headless snapshots and automated visual checks.
    pub fn apply_scene_idle(&mut self) {
        self.preset_index = 0;
        self.preset_menu_open = false;
        self.show_trim = false;
        self.meter_override = None;
        self.apply_preset_silent(0);
    }

    pub fn apply_scene_playing(&mut self) {
        self.preset_index = 3; // Warm Fuzzy Horn shows glowing tube + expressive mid-range
        self.preset_menu_open = false;
        self.show_trim = false;
        self.apply_preset_silent(3);
        let mut notes = [0_u64; 2];
        for n in [60_u8, 64, 67] {
            notes[(n >> 6) as usize] |= 1_u64 << (n & 63);
        }
        let snap = MeterSnapshot {
            peak_l: 0.78,
            peak_r: 0.74,
            rms_l: 0.44,
            rms_r: 0.42,
            kazoo_membrane: 0.86,
            fuzz_glow: 0.92,
            tape_vu: 1.04,
            tape_feedback_energy: 0.58,
            tape_speed: 1.18,
            tape_wobble: 0.35,
            active_voices: 3,
            active_notes: notes,
        };
        self.meter_override = Some(snap);
        self.current_meters = snap;
        self.push_live_from_meters(&snap, 0.25);
    }

    pub fn apply_scene_space_echo_menu(&mut self) {
        self.preset_index = 4; // Space Echo Mirliton
        self.preset_menu_open = true;
        self.show_trim = false;
        self.apply_preset_silent(4);
        let mut notes = [0_u64; 2];
        for n in [55_u8, 62] {
            notes[(n >> 6) as usize] |= 1_u64 << (n & 63);
        }
        let snap = MeterSnapshot {
            peak_l: 0.62,
            peak_r: 0.68,
            rms_l: 0.36,
            rms_r: 0.39,
            kazoo_membrane: 0.55,
            fuzz_glow: 0.64,
            tape_vu: 0.88,
            tape_feedback_energy: 0.82,
            tape_speed: 1.05,
            tape_wobble: -0.25,
            active_voices: 2,
            active_notes: notes,
        };
        self.meter_override = Some(snap);
        self.current_meters = snap;
        self.push_live_from_meters(&snap, 0.6);
    }

    pub fn apply_scene_trim(&mut self) {
        self.preset_index = 0;
        self.preset_menu_open = false;
        self.show_trim = true;
        self.meter_override = None;
        self.apply_preset_silent(0);
    }

    fn apply_preset_silent(&mut self, index: usize) {
        for &(id, plain) in PRESETS[index % PRESETS.len()].values {
            self.params.set(id, plain);
        }
    }

    pub(crate) fn set_param_normalized(&mut self, id: ParamId, norm: f32) {
        let clamped = norm.clamp(0.0, 1.0);
        self.params.set_normalized(id, clamped);
        if let Some(cb) = &self.on_param {
            cb(ParamGesture::Change(id, clamped));
        }
    }

    pub(crate) fn emit_param_gesture_begin(&self, id: ParamId) {
        if let Some(cb) = &self.on_param {
            cb(ParamGesture::Begin(id));
        }
    }

    pub(crate) fn emit_param_gesture_end(&self, id: ParamId) {
        if let Some(cb) = &self.on_param {
            cb(ParamGesture::End(id));
        }
    }

    pub(crate) fn push_note_event(&self, ev: NoteEvent) {
        let _ = self.ui_events.push(ev);
    }

    pub(crate) fn is_note_lit(&self, note: u8) -> bool {
        if self.mouse_note == Some(note) {
            return true;
        }
        if self.held_keys.values().any(|&n| n == note) {
            return true;
        }
        self.current_meters.is_note_active(note)
    }

    pub(crate) fn shift_octave(&mut self, delta: i8) {
        self.release_all_held_keys();
        let next = (self.base_note as i16 + delta as i16 * 12).clamp(24, 84) as u8;
        self.base_note = next;
    }

    fn release_all_held_keys(&mut self) {
        let notes: Vec<u8> = self.held_keys.drain().map(|(_, n)| n).collect();
        for note in notes {
            self.push_note_event(NoteEvent::NoteOff { note });
        }
        if let Some(note) = self.mouse_note.take() {
            self.push_note_event(NoteEvent::NoteOff { note });
        }
    }

    fn push_live_from_meters(&mut self, snap: &MeterSnapshot, t: f64) {
        let mem = snap.kazoo_membrane.clamp(0.0, 1.0);
        let jx = (t * 97.0).sin() as f32 * 1.65 * mem;
        let jy = (t * 131.0).cos() as f32 * 1.35 * mem;
        self.live.kazoo_jitter.set([jx, jy]);
        self.live
            .kazoo_tilt
            .set((t * 73.0).sin() as f32 * 0.017 * mem);
        self.live.kazoo_shimmer.set(mem * 0.55);

        let fuzz_param = self.params.get(ParamId::FilterFuzz).clamp(0.0, 1.0);
        let glow_target = (0.16 + 0.24 * fuzz_param + 0.68 * snap.fuzz_glow.clamp(0.0, 1.0))
            .clamp(0.16, 1.0);
        self.live.fuzz_opacity.set(glow_target);
        self.live
            .fuzz_halo
            .set((0.06 + 0.14 * fuzz_param + 0.36 * snap.fuzz_glow.clamp(0.0, 1.0)).clamp(0.0, 0.55));

        self.live.reel_angle.set(self.reel_angle_rad);
        self.live.vu_angle.set(vu_level_to_angle(snap.tape_vu));
    }
}

/// Maps `MeterSnapshot::tape_vu` (`0.0..=1.5`, `1.0` ≈ 0 dB) onto `vu-face.png` tick angles.
fn vu_level_to_angle(vu: f32) -> f32 {
    // Visual calibration against vu-face.png: -20 dB = -45°, 0 dB = +14°, +3 dB = +44°.
    let v = vu.clamp(0.0, 1.45);
    let deg = if v <= 1.0 {
        -45.0 + 59.0 * v.powf(0.72)
    } else {
        14.0 + 30.0 * ((v - 1.0) / 0.45).clamp(0.0, 1.0)
    };
    deg * PI / 180.0
}

/// Constructs initial [`KazooyahUiState`] ready for [`build_app_spec`] or `LayerHost`.
pub fn make_initial_state(
    params: Arc<ParamState>,
    meters: Arc<MeterState>,
    ui_events: Arc<UiEventQueue>,
    on_param: Option<ParamCallback>,
) -> KazooyahUiState {
    let assets = UiAssets::load();
    let current_meters = meters.snapshot();
    let mut state = KazooyahUiState {
        params,
        meters,
        ui_events,
        on_param,
        assets,
        live: LiveMeters::new(),
        preset_index: 0,
        preset_menu_open: false,
        show_trim: false,
        show_key_legends: true,
        base_note: 48, // C3..C5
        hovered_param: None,
        dragging_param: None,
        mouse_note: None,
        held_keys: HashMap::new(),
        meter_override: None,
        current_meters,
        reel_angle_rad: 0.0,
        reel_speed_smooth: 1.0,
        phase_secs: 0.0,
        last_time_secs: None,
        last_active_notes: current_meters.active_notes,
        last_active_voices: current_meters.active_voices,
    };
    state.push_live_from_meters(&current_meters, 0.0);
    state
}

/// Builds a Rune [`AppSpec`] configured for Kazooyah's Midnight Jazz Lounge interface.
pub fn build_app_spec(
    params: Arc<ParamState>,
    meters: Arc<MeterState>,
    ui_events: Arc<UiEventQueue>,
    on_param: Option<ParamCallback>,
) -> AppSpec<KazooyahUiState> {
    let _ = (params, meters, ui_events, on_param);
    AppSpec {
        title: "Kazooyah".into(),
        size: (WINDOW_WIDTH, WINDOW_HEIGHT),
        min_size: Some((960.0, 620.0)),
        init: missing_stateless_init,
        view: render_view,
        scenes: &[
            ("idle", KazooyahUiState::apply_scene_idle),
            ("playing", KazooyahUiState::apply_scene_playing),
            (
                "space_echo_menu",
                KazooyahUiState::apply_scene_space_echo_menu,
            ),
            ("trim", KazooyahUiState::apply_scene_trim),
        ],
        fonts: &[],
        families: (
            "Georgia, 'Iowan Old Style', 'Times New Roman', serif",
            "ui-monospace, Menlo, monospace",
        ),
        setup: None,
        poll: Some(poll_state),
        on_key: Some(handle_key),
    }
}

fn missing_stateless_init() -> KazooyahUiState {
    make_initial_state(
        Arc::new(ParamState::new()),
        Arc::new(MeterState::new()),
        Arc::new(UiEventQueue::new()),
        None,
    )
}

/// Frame polling callback driven by Rune's host timer or `LayerHost`.
///
/// Updates live transforms (`Live<T>`) at 60 fps and returns `true` only when discrete
/// UI elements (active MIDI notes or voice count pill) need a view rebuild.
pub fn poll_state(state: &mut KazooyahUiState, t: f64, tx: &mut Tx) -> bool {
    let dt = match state.last_time_secs {
        Some(prev) if t >= prev => (t - prev).clamp(0.0, 0.1),
        _ => 1.0 / 60.0,
    };
    state.last_time_secs = Some(t);
    state.phase_secs += dt;

    let snap = state
        .meter_override
        .unwrap_or_else(|| state.meters.snapshot());
    state.current_meters = snap;

    let delay_on = state.params.get(ParamId::DelayEnabled) >= 0.5;
    let target_speed = if delay_on {
        snap.tape_speed.clamp(0.1, 3.0)
    } else {
        0.0
    };
    let alpha = (dt as f32 * 5.0).clamp(0.0, 1.0);
    state.reel_speed_smooth += (target_speed - state.reel_speed_smooth) * alpha;
    let wobble_mod = 1.0 + 0.025 * snap.tape_wobble.clamp(-1.0, 1.0);
    state.reel_angle_rad -= dt as f32 * 1.45 * state.reel_speed_smooth * wobble_mod;

    state.push_live_from_meters(&snap, state.phase_secs);

    let discrete_changed = snap.active_notes != state.last_active_notes
        || snap.active_voices != state.last_active_voices;
    if discrete_changed {
        state.last_active_notes = snap.active_notes;
        state.last_active_voices = snap.active_voices;
        tx.instant();
        true
    } else {
        tx.live_only();
        false
    }
}

/// Handles computer keyboard playback (`Z..M`, `Q..I`), octave shifts (`[`/`]`, `-`/`=`),
/// preset stepping, and `Escape` to close menus or trigger panic all-notes-off.
pub fn handle_key(state: &mut KazooyahUiState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Escape => {
            if state.preset_menu_open {
                state.preset_menu_open = false;
                tx.instant();
                return true;
            }
            if state.show_trim {
                state.show_trim = false;
                tx.instant();
                return true;
            }
            state.release_all_held_keys();
            state.push_note_event(NoteEvent::AllNotesOff);
            tx.instant();
            true
        }
        Key::Text(s) if !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt => {
            let mut chars = s.chars();
            let Some(ch) = chars.next() else {
                return false;
            };
            if chars.next().is_some() {
                return false;
            }
            match ch {
                '[' | '-' => {
                    state.shift_octave(-1);
                    tx.instant();
                    true
                }
                ']' | '=' => {
                    state.shift_octave(1);
                    tx.instant();
                    true
                }
                _ => {
                    if let Some(semi) = key_char_to_semitone(ch) {
                        let lc = ch.to_ascii_lowercase();
                        if !state.held_keys.contains_key(&lc) {
                            let note = state.base_note.saturating_add(semi);
                            state.held_keys.insert(lc, note);
                            state.push_note_event(NoteEvent::NoteOn {
                                note,
                                velocity: 0.84,
                            });
                            tx.instant();
                        }
                        return true;
                    }
                    false
                }
            }
        }
        _ => false,
    }
}

fn handle_key_up(state: &mut KazooyahUiState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if let Key::Text(s) = &ev.key
        && let Some(ch) = s.chars().next()
    {
        let lc = ch.to_ascii_lowercase();
        if let Some(note) = state.held_keys.remove(&lc) {
            state.push_note_event(NoteEvent::NoteOff { note });
            tx.instant();
            return true;
        }
    }
    false
}

/// Top-level Rune view renderer for Kazooyah (`1080 × 700` logical coordinate space).
pub fn render_view(state: &KazooyahUiState, cx: &mut Cx<KazooyahUiState>) -> El {
    let titlebar_inset = cx.titlebar_inset();
    let mut root = el()
        .key("kazooyah-root")
        .size(WINDOW_WIDTH, WINDOW_HEIGHT)
        .fill(WALNUT_DARK)
        .on_key_up(handle_key_up)
        // Left & right walnut cheeks.
        .child(walnut_cheek(0.0, state))
        .child(walnut_cheek(WINDOW_WIDTH - CHEEK_W, state))
        // Centre chassis column.
        .child(
            el().absolute(CHEEK_W, 0.0)
                .size(FACE_W, WINDOW_HEIGHT)
                .child(header_bar(state, titlebar_inset))
                .child(enamel_faceplate(state))
                .child(el().absolute(0.0, RAIL_Y).child(keybed_rail(state)))
                .child(el().absolute(0.0, KEYBED_Y).child(keyboard_bed(state))),
        );

    if state.show_trim {
        root = root.child(trim_drawer_overlay(state));
    }
    if state.preset_menu_open {
        root = root.child(preset_menu_overlay(state));
    }
    root
}

fn walnut_cheek(x: f32, state: &KazooyahUiState) -> El {
    let inner_border = if x == 0.0 {
        [0.0, 1.5, 0.0, 0.0]
    } else {
        [0.0, 0.0, 0.0, 1.5]
    };
    el().absolute(x, 0.0)
        .size(CHEEK_W, WINDOW_HEIGHT)
        .pixels_fit(&state.assets.bg_walnut, SurfaceFit::Fill)
        .border_sides(inner_border, rgba(0x8D, 0x6B, 0x3B, 0.55))
        .child(
            el().size(CHEEK_W, WINDOW_HEIGHT)
                .fill(rgba(0x18, 0x0C, 0x05, 0.28)),
        )
}

fn header_bar(state: &KazooyahUiState, titlebar_inset: f32) -> El {
    let preset = &PRESETS[state.preset_index % PRESETS.len()];
    let active_voices = state.current_meters.active_voices;
    let voicing = active_voices > 0;
    let has_mac_lights = titlebar_inset > 0.0;
    let wordmark_x = if has_mac_lights {
        (titlebar_inset - CHEEK_W + 16.0).clamp(28.0, 96.0)
    } else {
        28.0
    };
    let wordmark_style = if has_mac_lights {
        rune::TextStyle::new(27.0, 800.0).tracking(1.3)
    } else {
        style_wordmark()
    };
    let wordmark_y = if has_mac_lights { 17.0 } else { 15.0 };

    let step_btn = |key: &'static str, glyph: &'static str, delta: isize| {
        el().key(key)
            .size(28.0, 32.0)
            .center()
            .cursor(Cursor::Pointer)
            .child(
                text(glyph)
                    .font(rune::TextStyle::new(15.0, 700.0))
                    .color(rgb(0x52, 0x39, 0x20)),
            )
            .on_press(move |s: &mut KazooyahUiState, tx: &mut Tx| {
                let len = PRESETS.len() as isize;
                let next = (s.preset_index as isize + delta).rem_euclid(len) as usize;
                s.apply_preset(next);
                s.preset_menu_open = false;
                tx.instant();
            })
    };

    let preset_pill = el()
        .absolute(302.0, 15.0)
        .size(374.0, 38.0)
        .radius(19.0)
        .gradient(rgb(0x6E, 0x4E, 0x24), rgb(0xA8, 0x79, 0x3B))
        .border(1.4, BRASS_BRIGHT)
        .box_shadow(Shadow {
            x: 0.0,
            y: 3.0,
            blur: 8.0,
            spread: 0.0,
            color: rgba(0, 0, 0, 0.55),
            inset: false,
        })
        .child(
            row()
                .absolute(3.0, 3.0)
                .size(368.0, 32.0)
                .radius(16.0)
                .gradient(PARCHMENT_TOP, PARCHMENT_BOT)
                .border(0.8, rgba(0x3B, 0x20, 0x10, 0.45))
                .items_center()
                .child(step_btn("preset-prev", "‹", -1))
                .child(
                    row()
                        .key("preset-plate")
                        .grow(1.0)
                        .h(32.0)
                        .center()
                        .gap(8.0)
                        .cursor(Cursor::Pointer)
                        .child(
                            text(preset.name)
                                .font(style_preset_name())
                                .color(ESPRESSO_INK),
                        )
                        .child(
                            text("▾")
                                .font(rune::TextStyle::new(11.0, 700.0))
                                .color(rgba(0x3B, 0x20, 0x10, 0.65)),
                        )
                        .on_press(|s: &mut KazooyahUiState, tx: &mut Tx| {
                            s.preset_menu_open = !s.preset_menu_open;
                            tx.instant();
                        }),
                )
                .child(step_btn("preset-next", "›", 1)),
        );

    let voice_badge = row()
        .absolute(692.0, 22.0)
        .h(24.0)
        .px(10.0)
        .gap(6.0)
        .radius(12.0)
        .items_center()
        .fill(rgba(0x16, 0x0E, 0x08, 0.68))
        .border(1.0, if voicing { AMBER_GLOW } else { BRASS_DARK })
        .child(
            el().size(8.5, 8.5)
                .radius(4.25)
                .fill(if voicing { AMBER_HOT } else { rgb(0x6E, 0x4A, 0x24) })
                .box_shadow(Shadow {
                    x: 0.0,
                    y: 0.0,
                    blur: if voicing { 9.0 } else { 0.0 },
                    spread: if voicing { 1.0 } else { 0.0 },
                    color: rgba(0xFF, 0x9F, 0x2E, if voicing { 0.85 } else { 0.0 }),
                    inset: false,
                }),
        )
        .child(
            text(if voicing {
                format!("{active_voices} VOX")
            } else {
                "READY".to_string()
            })
            .font(style_pill_label())
            .color(if voicing { AMBER_HOT } else { CREAM_MUTED }),
        );

    let trim_btn = el()
        .key("trim-toggle")
        .absolute(776.0, 22.0)
        .h(24.0)
        .px(11.0)
        .radius(12.0)
        .center()
        .cursor(Cursor::Pointer)
        .fill(if state.show_trim {
            rgba(0x4E, 0x34, 0x16, 0.94)
        } else {
            rgba(0x16, 0x0E, 0x08, 0.68)
        })
        .border(1.0, if state.show_trim { AMBER_GLOW } else { BRASS_MID })
        .child(
            text("TRIM")
                .font(style_pill_label())
                .color(if state.show_trim { AMBER_HOT } else { CREAM_INK }),
        )
        .on_press(|s: &mut KazooyahUiState, tx: &mut Tx| {
            s.show_trim = !s.show_trim;
            tx.instant();
        });

    let mut bar = el()
        .size(FACE_W, HEADER_H)
        .pixels_fit(&state.assets.bg_walnut, SurfaceFit::Fill)
        .border_sides([0.0, 0.0, 2.0, 0.0], BRASS_MID)
        // Subtle dark walnut vignette + corner screws.
        .child(
            el().size(FACE_W, HEADER_H)
                .gradient(rgba(0x00, 0x00, 0x00, 0.08), rgba(0x16, 0x0A, 0x04, 0.42)),
        );
    if has_mac_lights {
        bar = bar.window_drag();
    } else {
        bar = bar.child(el().absolute(7.0, 7.0).child(brass_screw(8.0)));
    }
    bar.child(el().absolute(7.0, HEADER_H - 15.0).child(brass_screw(8.0)))
        .child(el().absolute(FACE_W - 15.0, 7.0).child(brass_screw(8.0)))
        .child(
            el().absolute(FACE_W - 15.0, HEADER_H - 15.0)
                .child(brass_screw(8.0)),
        )
        // Flared serif brass wordmark, shifted past macOS traffic lights when present.
        .child(
            text("KAZOOYAH")
                .absolute(wordmark_x + 1.0, wordmark_y + 2.0)
                .font(wordmark_style)
                .color(rgba(0x1A, 0x0E, 0x06, 0.85)),
        )
        .child(
            text("KAZOOYAH")
                .absolute(wordmark_x, wordmark_y)
                .font(wordmark_style)
                .color(BRASS_BRIGHT),
        )
        .child(
            text("MIRLITON SYNTH")
                .absolute(wordmark_x + 2.0, 48.0)
                .font(rune::TextStyle::new(8.2, 600.0).tracking(2.0))
                .color(rgba(0xC8, 0x91, 0x4A, 0.72)),
        )
        .child(preset_pill)
        .child(voice_badge)
        .child(trim_btn)
        // Master label + brass knob vertically centred with generous header breathing room.
        .child(
            text("MASTER")
                .absolute(886.0, 27.0)
                .font(style_bay_header())
                .color(CREAM_INK),
        )
        .child(
            el().absolute(964.0, 9.0).child(brass_knob(
                state,
                KnobSpec {
                    id: ParamId::OutputGainDb,
                    label: "",
                    diameter: 33.0,
                    bipolar: false,
                    show_overload_rust: false,
                    hero: false,
                    always_show_value: false,
                },
            )),
        )
}

fn enamel_faceplate(state: &KazooyahUiState) -> El {
    let e1 = state.current_meters.kazoo_membrane;
    let e2 = state
        .current_meters
        .fuzz_glow
        .max(state.current_meters.peak_l.max(state.current_meters.peak_r));

    el().absolute(0.0, HEADER_H)
        .size(FACE_W, FACE_H)
        .pixels_fit(&state.assets.bg_enamel, SurfaceFit::Fill)
        // Soft top-edge shadow beneath the walnut header bar.
        .child(
            el().absolute(0.0, 0.0)
                .size(FACE_W, 18.0)
                .gradient(rgba(0x00, 0x00, 0x00, 0.42), rgba(0x00, 0x00, 0x00, 0.0)),
        )
        .child(bay_kazoo_mic(state))
        .child(
            el().absolute(BAY1_X + BAY1_W + 1.0, 178.0)
                .child(signal_arrow(e1, 24.0, 36.0)),
        )
        .child(bay_fuzz_lpf(state))
        .child(
            el().absolute(BAY2_X + BAY2_W + 1.0, 178.0)
                .child(signal_arrow(e2, 24.0, 36.0)),
        )
        .child(bay_tape_delay(state))
        // Corner chassis screws matching hardware aesthetic.
        .child(el().absolute(6.0, 10.0).child(brass_screw(8.0)))
        .child(el().absolute(6.0, FACE_H - 18.0).child(brass_screw(8.0)))
        .child(el().absolute(FACE_W - 14.0, 10.0).child(brass_screw(8.0)))
        .child(
            el().absolute(FACE_W - 14.0, FACE_H - 18.0)
                .child(brass_screw(8.0)),
        )
}

fn bay_frame(x: f32, w: f32, title: &'static str) -> El {
    let title_w = (title.len() as f32 * 9.8 + 26.0).min(w - 32.0);
    let title_x = (w - title_w) * 0.5;
    el().absolute(x, BAY_Y)
        .size(w, BAY_H)
        .radius(12.0)
        .fill(ENAMEL_BAY_TINT)
        .border(1.5, BRASS_MID)
        .box_shadow(Shadow {
            x: 0.0,
            y: 2.0,
            blur: 10.0,
            spread: 0.0,
            color: rgba(0, 0, 0, 0.28),
            inset: true,
        })
        // Enamel plate interrupting the top brass rule for the bay title.
        .child(
            el().absolute(title_x, -9.0)
                .size(title_w, 18.0)
                .radius(4.0)
                .fill(ENAMEL_BAY_HEADER)
                .center()
                .child(text(title).font(style_bay_header()).color(CREAM_INK)),
        )
}

fn bay_kazoo_mic(state: &KazooyahUiState) -> El {
    let kazoo_el = el()
        .key("kazoo-sprite")
        .absolute(14.0, 48.0)
        .size(162.0, 97.0)
        .origin(0.5, 0.5)
        .live_offset(&state.live.kazoo_jitter)
        .live_rotation(&state.live.kazoo_tilt)
        .child(
            el().size(162.0, 97.0)
                .pixels_fit(&state.assets.kazoo, SurfaceFit::Fit),
        )
        // Soft radial shimmering mirliton turret halo keyed to kazoo_membrane.
        .child(
            el().absolute(38.0, 8.0)
                .size(56.0, 40.0)
                .radial_gradient(
                    [0.5, 0.5],
                    [28.0, 20.0],
                    [
                        (0.0, rgba(0xFF, 0xD2, 0x78, 0.72)),
                        (0.55, rgba(0xFF, 0x9F, 0x2E, 0.22)),
                        (1.0, rgba(0xFF, 0x9F, 0x2E, 0.0)),
                    ],
                )
                .live_opacity(&state.live.kazoo_shimmer),
        );

    let knob = |id: ParamId, label: &'static str, cx: f32, cy: f32, d: f32| {
        let box_sz = d + 17.0;
        el().absolute(cx - box_sz * 0.5, cy - box_sz * 0.5)
            .child(brass_knob(
                state,
                KnobSpec {
                    id,
                    label,
                    diameter: d,
                    bipolar: false,
                    show_overload_rust: false,
                    hero: false,
                    always_show_value: false,
                },
            ))
    };

    bay_frame(BAY1_X, BAY1_W, "KAZOO & MIC")
        .child(kazoo_el)
        // Ribbon microphone resting tall between left knobs and right toggle.
        .child(
            el().absolute(172.0, 26.0)
                .size(86.0, 192.0)
                .pixels_fit(&state.assets.ribbon_mic, SurfaceFit::Fit),
        )
        .child(
            el().absolute(266.0, 82.0)
                .child(voice_mode_toggle(state)),
        )
        .child(knob(ParamId::KazooBody, "BODY", 52.0, 212.0, 40.0))
        .child(knob(ParamId::KazooBuzz, "BUZZ", 126.0, 212.0, 40.0))
        .child(knob(ParamId::KazooVibrato, "VIBRATO", 52.0, 298.0, 40.0))
        .child(knob(ParamId::KazooMicWarmth, "MIC", 126.0, 298.0, 40.0))
        .child(knob(ParamId::KazooPreampDrive, "PREAMP", 215.0, 298.0, 36.0))
        .child(knob(ParamId::KazooGlide, "GLIDE", 282.0, 298.0, 36.0))
}

fn bay_fuzz_lpf(state: &KazooyahUiState) -> El {
    let cutoff = state.params.get(ParamId::FilterCutoff);
    let reso = state.params.get(ParamId::FilterResonance);
    let fuzz = state.params.get(ParamId::FilterFuzz);

    let knob = |id: ParamId, label: &'static str, cx: f32, cy: f32, d: f32, bipolar: bool| {
        let box_sz = d + 17.0;
        el().absolute(cx - box_sz * 0.5, cy - box_sz * 0.5)
            .child(brass_knob(
                state,
                KnobSpec {
                    id,
                    label,
                    diameter: d,
                    bipolar,
                    show_overload_rust: false,
                    hero: false,
                    always_show_value: false,
                },
            ))
    };

    bay_frame(BAY2_X, BAY2_W, "WARM FUZZ LPF")
        // Soft radial tungsten backlight pulsing warmly behind the tube cage.
        .child(
            el().absolute(28.0, -2.0)
                .size(220.0, 214.0)
                .radial_gradient(
                    [0.5, 0.5],
                    [108.0, 105.0],
                    [
                        (0.0, rgba(0xFF, 0xB8, 0x4E, 0.75)),
                        (0.48, rgba(0xFF, 0x90, 0x20, 0.30)),
                        (1.0, rgba(0xFF, 0x80, 0x00, 0.0)),
                    ],
                )
                .live_opacity(&state.live.fuzz_halo),
        )
        // Pixel-registered unlit base + live-opacity glowing tube overlay.
        .child(
            el().absolute(55.0, 22.0)
                .size(166.0, 166.0)
                .pixels_fit(&state.assets.fuzz_tube_off, SurfaceFit::Fit),
        )
        .child(
            el().absolute(55.0, 22.0)
                .size(166.0, 166.0)
                .pixels_fit(&state.assets.fuzz_tube_on, SurfaceFit::Fit)
                .live_opacity(&state.live.fuzz_opacity),
        )
        // Compact animated 4-pole ladder filter response curve.
        .child(
            el().absolute(38.0, 194.0)
                .child(filter_response_curve(cutoff, reso, fuzz, 200.0, 26.0)),
        )
        // Flanking filter controls.
        .child(knob(ParamId::FilterResonance, "RESO", 46.0, 256.0, 38.0, false))
        .child(knob(ParamId::FilterEnvAmount, "ENV AMT", 46.0, 326.0, 38.0, true))
        .child(knob(ParamId::FilterFuzz, "FUZZ", 230.0, 256.0, 38.0, false))
        .child(knob(ParamId::FilterKeytrack, "KEYTRK", 230.0, 326.0, 38.0, false))
        // Hero CUTOFF knob centred with luminous amber arc.
        .child(
            el().absolute(138.0 - 44.0, 290.0 - 44.0)
                .child(brass_knob(
                    state,
                    KnobSpec {
                        id: ParamId::FilterCutoff,
                        label: "CUTOFF",
                        diameter: 66.0,
                        bipolar: false,
                        show_overload_rust: false,
                        hero: true,
                        always_show_value: true,
                    },
                )),
        )
}

/// Draws brown magnetic tape segments running from both reels through the head block.
fn tape_ribbon_paths() -> El {
    let left_path = Path::new()
        .move_to([65.0, 118.0])
        .line_to([68.0, 162.0])
        .line_to([90.0, 164.0]);
    let right_path = Path::new()
        .move_to([285.0, 118.0])
        .line_to([282.0, 162.0])
        .line_to([260.0, 164.0]);
    let s = Shape::new()
        .stroke_path(&left_path, 3.8, LineCap::Round, TAPE_RIBBON_SHADE)
        .stroke_path(&left_path, 2.2, LineCap::Round, TAPE_RIBBON)
        .stroke_path(&right_path, 3.8, LineCap::Round, TAPE_RIBBON_SHADE)
        .stroke_path(&right_path, 2.2, LineCap::Round, TAPE_RIBBON);
    canvas(s).size(BAY3_W, 190.0)
}

fn bay_tape_delay(state: &KazooyahUiState) -> El {
    let vu_w = 166.0;
    let vu_h = 88.0;
    let vu_x = 22.0;
    let vu_y = 194.0;
    let pivot_x = vu_w * 0.50;
    let pivot_y = vu_h * 0.91;
    let needle_len = vu_h * 0.64;

    let needle_shape = Shape::new()
        .line(
            [4.0, needle_len],
            [4.0, 0.0],
            2.1,
            LineCap::Round,
            ESPRESSO_INK,
        )
        .line([4.0, 10.0], [4.0, 0.0], 1.5, LineCap::Round, RUST_OVERLOAD);

    let vu_meter = el()
        .absolute(vu_x, vu_y)
        .size(vu_w, vu_h)
        .clip_rounded(6.0)
        .box_shadow(Shadow {
            x: 0.0,
            y: 3.0,
            blur: 8.0,
            spread: 0.0,
            color: rgba(0, 0, 0, 0.52),
            inset: false,
        })
        .child(
            el().size(vu_w, vu_h)
                .pixels_fit(&state.assets.vu_face, SurfaceFit::Fit),
        )
        // Live spring-damped dark espresso pointer emerging cleanly from pivot cap.
        .child(
            el().key("vu-needle")
                .absolute(pivot_x - 4.0, pivot_y - needle_len)
                .size(8.0, needle_len)
                .origin(0.5, 1.0)
                .live_rotation(state.live.vu_angle.smooth(Spring::new(0.18, 0.12)))
                .child(canvas(needle_shape).size(8.0, needle_len)),
        )
        // Tiny cap masking the base of the needle right over the dial's dark dome.
        .child(
            el().absolute(pivot_x - 10.0, pivot_y - 6.0)
                .size(20.0, 12.0)
                .corners([10.0, 10.0, 2.0, 2.0])
                .fill(rgb(0x28, 0x1D, 0x16)),
        );

    let knob = |id: ParamId, label: &'static str, cx: f32, overload: bool| {
        let d = 38.0;
        let box_sz = d + 17.0;
        el().absolute(cx - box_sz * 0.5, 322.0 - box_sz * 0.5)
            .child(brass_knob(
                state,
                KnobSpec {
                    id,
                    label,
                    diameter: d,
                    bipolar: false,
                    show_overload_rust: overload,
                    hero: false,
                    always_show_value: false,
                },
            ))
    };

    bay_frame(BAY3_X, BAY3_W, "ANALOGUE TAPE DELAY")
        .child(tape_ribbon_paths())
        // Two counter-clockwise spinning brass tape reels.
        .child(
            el().key("tape-reel-left")
                .absolute(108.0 - 57.0, 86.0 - 57.0)
                .size(114.0, 114.0)
                .origin(0.5, 0.5)
                .live_rotation(&state.live.reel_angle)
                .child(
                    el().size(114.0, 114.0)
                        .pixels_fit(&state.assets.tape_reel, SurfaceFit::Fit),
                ),
        )
        .child(
            el().key("tape-reel-right")
                .absolute(242.0 - 57.0, 86.0 - 57.0)
                .size(114.0, 114.0)
                .origin(0.5, 0.5)
                .live_rotation(&state.live.reel_angle)
                .child(
                    el().size(114.0, 114.0)
                        .pixels_fit(&state.assets.tape_reel, SurfaceFit::Fit),
                ),
        )
        // Copper & brass magnetic head assembly spanning the bottom gap.
        .child(
            el().absolute(175.0 - 106.0, 134.0)
                .size(212.0, 50.0)
                .pixels_fit(&state.assets.tape_heads, SurfaceFit::Fit),
        )
        .child(vu_meter)
        // Delay ON/BYP + SYNC pills stacked cleanly above the 5-position MODE dial.
        .child(
            row()
                .absolute(196.0, 190.0)
                .w(136.0)
                .gap(6.0)
                .center()
                .child(delay_enable_pill(state))
                .child(sync_division_pill(state)),
        )
        .child(
            el().absolute(202.0, 212.0)
                .w(124.0)
                .center()
                .child(head_mode_selector(state)),
        )
        // Five primary delay knobs evenly spaced along the bottom edge.
        .child(knob(ParamId::DelayTimeMs, "TIME", 41.0, false))
        .child(knob(ParamId::DelayFeedback, "FEEDBACK", 108.0, true))
        .child(knob(ParamId::DelayMix, "MIX", 175.0, false))
        .child(knob(ParamId::DelayWowFlutter, "WOW", 242.0, false))
        .child(knob(ParamId::DelayTapeAge, "AGE", 309.0, false))
}

/// Secondary fine-trim drawer exposing the remaining 7 `kazooyah-dsp` parameters cleanly.
fn trim_drawer_overlay(state: &KazooyahUiState) -> El {
    let knob = |id: ParamId, label: &'static str| {
        brass_knob(
            state,
            KnobSpec {
                id,
                label,
                diameter: 36.0,
                bipolar: false,
                show_overload_rust: false,
                hero: false,
                always_show_value: false,
            },
        )
    };

    el().key("trim-scrim")
        .absolute(CHEEK_W, HEADER_H)
        .size(FACE_W, 132.0)
        .on_background_press(|s: &mut KazooyahUiState, tx: &mut Tx| {
            s.show_trim = false;
            tx.instant();
        })
        .child(
            el().key("trim-drawer")
                .absolute(190.0, 10.0)
                .size(660.0, 114.0)
                .radius(12.0)
                .fill(MENU_BG)
                .border(1.5, BRASS_BRIGHT)
                .box_shadow(Shadow {
                    x: 0.0,
                    y: 8.0,
                    blur: 22.0,
                    spread: 0.0,
                    color: rgba(0, 0, 0, 0.78),
                    inset: false,
                })
                .child(
                    col()
                        .size(660.0, 114.0)
                        .px(20.0)
                        .py(10.0)
                        .gap(6.0)
                        .child(
                            row()
                                .items_center()
                                .child(
                                    text("FINE STUDIO TRIM  ·  KAZOO & TAPE")
                                        .font(style_bay_header())
                                        .color(BRASS_BRIGHT)
                                        .grow(1.0),
                                )
                                .child(
                                    el().key("trim-close")
                                        .px(8.0)
                                        .py(2.0)
                                        .radius(4.0)
                                        .cursor(Cursor::Pointer)
                                        .border(0.8, BRASS_DARK)
                                        .child(text("DONE").font(style_pill_label()).color(CREAM_INK))
                                        .on_press(|s: &mut KazooyahUiState, tx: &mut Tx| {
                                            s.show_trim = false;
                                            tx.instant();
                                        }),
                                ),
                        )
                        .child(
                            row()
                                .gap(26.0)
                                .center()
                                .child(knob(ParamId::KazooBreath, "BREATH"))
                                .child(knob(ParamId::KazooVowel, "VOWEL"))
                                .child(knob(ParamId::KazooAttack, "ATTACK"))
                                .child(knob(ParamId::KazooRelease, "RELEASE"))
                                .child(knob(ParamId::KazooAirRoom, "AIR"))
                                .child(knob(ParamId::DelayHiss, "TAPE HISS")),
                        ),
                ),
        )
}

/// In-tree preset selector menu (avoids OS popup windows inside VST3/AU hosts).
fn preset_menu_overlay(state: &KazooyahUiState) -> El {
    let menu_w = 576.0;
    let menu_x = CHEEK_W + 302.0 + (374.0 - menu_w) * 0.5;
    let menu_y = 58.0;

    let mut list = col().w(menu_w).gap(2.0).padding(8.0);
    for (idx, preset) in PRESETS.iter().enumerate() {
        let selected = idx == state.preset_index;
        let row_el = row()
            .key(format!("preset-item-{idx}"))
            .w(menu_w - 16.0)
            .px(12.0)
            .py(7.0)
            .radius(6.0)
            .items_center()
            .gap(12.0)
            .fill(if selected {
                MENU_ROW_ACTIVE
            } else {
                Color::TRANSPARENT
            })
            .border(
                if selected { 1.0 } else { 0.0 },
                if selected {
                    rgba(0xFF, 0x9F, 0x2E, 0.55)
                } else {
                    Color::TRANSPARENT
                },
            )
            .cursor(Cursor::Pointer)
            .child(
                col()
                    .w(448.0)
                    .gap(1.5)
                    .child(
                        text(preset.name)
                            .font(rune::TextStyle::new(13.0, if selected { 700.0 } else { 500.0 }))
                            .color(if selected { AMBER_HOT } else { CREAM_INK }),
                    )
                    .child(
                        text(preset.description)
                            .w(448.0)
                            .font(rune::TextStyle::new(9.5, 400.0))
                            .color(CREAM_MUTED)
                            .truncate(),
                    ),
            )
            .child(
                el().w(74.0)
                    .h(18.0)
                    .radius(4.0)
                    .fill(rgba(0xC8, 0x91, 0x4A, 0.16))
                    .border(0.7, rgba(0xC8, 0x91, 0x4A, 0.35))
                    .center()
                    .child(
                        text(preset.category.to_uppercase())
                            .font(rune::TextStyle::new(7.8, 600.0).tracking(0.6))
                            .color(BRASS_BRIGHT),
                    ),
            )
            .on_press(move |s: &mut KazooyahUiState, tx: &mut Tx| {
                s.apply_preset(idx);
                s.preset_menu_open = false;
                tx.instant();
            });
        list = list.child(row_el);
    }

    el().key("preset-menu-scrim")
        .absolute(0.0, 0.0)
        .size(WINDOW_WIDTH, WINDOW_HEIGHT)
        .fill(rgba(0x00, 0x00, 0x00, 0.28))
        .on_background_press(|s: &mut KazooyahUiState, tx: &mut Tx| {
            s.preset_menu_open = false;
            tx.instant();
        })
        .child(
            el().key("preset-menu-panel")
                .absolute(menu_x, menu_y)
                .w(menu_w)
                .radius(10.0)
                .fill(MENU_BG)
                .border(1.5, BRASS_BRIGHT)
                .box_shadow(Shadow {
                    x: 0.0,
                    y: 12.0,
                    blur: 28.0,
                    spread: 0.0,
                    color: rgba(0x00, 0x00, 0x00, 0.85),
                    inset: false,
                })
                .child(list),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyboard::hit_test_keyboard;
    use std::sync::Mutex;

    #[test]
    fn embeds_all_assets_and_builds_view() {
        let params = Arc::new(ParamState::new());
        let meters = Arc::new(MeterState::new());
        let q = Arc::new(UiEventQueue::new());
        let state = make_initial_state(params, meters, q, None);
        let mut rt = rune::Runtime::new(
            state,
            render_view,
            (WINDOW_WIDTH, WINDOW_HEIGHT),
            rune::Env::new(true, 1.0),
        );
        rt.poll = Some(poll_state);
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
    }

    #[test]
    fn keyboard_hit_testing_prefers_black_keys() {
        // C#3 seam sits around white_w * 0.96 ≈ 66.56 px at y=40.
        let (note, vel) = hit_test_keyboard(66.5, 40.0, 48).expect("should hit C#3");
        assert_eq!(note, 49);
        assert!((0.35..=1.0).contains(&vel));
        // Same x near the bottom hits white key C3/D3.
        let (low_note, low_vel) = hit_test_keyboard(30.0, 180.0, 48).expect("should hit C3");
        assert_eq!(low_note, 48);
        assert!(low_vel > 0.85);
    }

    #[test]
    fn param_gesture_callback_fires_on_preset_change() {
        let events: Arc<Mutex<Vec<ParamGesture>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        let cb: ParamCallback = Arc::new(move |g| sink.lock().unwrap().push(g));
        let mut state = make_initial_state(
            Arc::new(ParamState::new()),
            Arc::new(MeterState::new()),
            Arc::new(UiEventQueue::new()),
            Some(cb),
        );
        state.apply_preset(4);
        let captured = events.lock().unwrap();
        assert!(captured.iter().any(|g| matches!(g, ParamGesture::Begin(ParamId::DelayHeadMode))));
        assert!(captured.iter().any(|g| matches!(g, ParamGesture::Change(ParamId::DelayHeadMode, _))));
        assert!(captured.iter().any(|g| matches!(g, ParamGesture::End(ParamId::DelayHeadMode))));
    }
}
