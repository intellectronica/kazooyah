//! Reusable vintage hardware widgets: brass rotary knobs, toggles, mode selector,
//! signal-flow arrows, brass screws, and live 4-pole LPF response curve.

use std::f32::consts::{FRAC_PI_2, PI};

use kazooyah_dsp::{HeadMode, ParamId, SyncDivision, VoiceMode};
use rune::{
    Color, Cursor, Drag, El, LineCap, Path, Phase, Shadow, Shape, SurfaceFit, canvas, col, el,
    row, text,
};

use crate::KazooyahUiState;
use crate::theme::*;

/// Total angular sweep of rotary knobs: -135° to +135° around 12 o'clock.
const KNOB_HALF_SWEEP: f32 = 135.0 * PI / 180.0;

/// Returns a polyline along a circular arc centred at `(cx, cy)` with radius `r`.
/// Angles are measured clockwise from 12 o'clock (`0.0` = straight up).
fn arc_points(cx: f32, cy: f32, r: f32, a0: f32, a1: f32, steps: usize) -> Vec<[f32; 2]> {
    let n = steps.max(2);
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let a = a0 + (a1 - a0) * t - FRAC_PI_2;
            [cx + a.cos() * r, cy + a.sin() * r]
        })
        .collect()
}

/// Decorative slotted brass chassis screw.
pub fn brass_screw(size: f32) -> El {
    let r = size * 0.5;
    let s = Shape::new()
        .line(
            [r * 0.38, r * 1.48],
            [r * 1.62, r * 0.52],
            (size * 0.14).max(1.0),
            LineCap::Round,
            rgba(0x1E, 0x13, 0x0A, 0.78),
        )
        .line(
            [r * 0.42, r * 1.56],
            [r * 1.66, r * 0.60],
            0.7,
            LineCap::Round,
            rgba(0xF6, 0xD7, 0x9C, 0.35),
        );
    el().size(size, size)
        .radius(r)
        .gradient(rgb(0x8D, 0x67, 0x39), rgb(0x3D, 0x29, 0x15))
        .border(0.8, rgba(0x14, 0x0D, 0x07, 0.75))
        .shadow(1.0, 2.0, rgba(0, 0, 0, 0.55))
        .child(canvas(s).size(size, size))
}

/// Glowing amber signal-flow arrow connecting adjacent bays.
pub fn signal_arrow(energy: f32, width: f32, height: f32) -> El {
    let e = energy.clamp(0.0, 1.0);
    let cy = height * 0.5;
    let x0 = 2.0;
    let x1 = width - 4.0;
    let shaft_col = Color {
        r: 0.90 + 0.10 * e,
        g: 0.58 + 0.24 * e,
        b: 0.20 + 0.22 * e,
        a: 0.42 + 0.58 * e,
    };
    let head_col = Color {
        r: 1.0,
        g: 0.74 + 0.16 * e,
        b: 0.30 + 0.22 * e,
        a: 0.52 + 0.48 * e,
    };
    let glow_a = 0.14 + 0.56 * e;
    let s = Shape::new()
        .line([x0, cy], [x1 - 2.0, cy], 2.2, LineCap::Round, shaft_col)
        .line([x1 - 7.0, cy - 5.5], [x1, cy], 2.2, LineCap::Round, head_col)
        .line([x1 - 7.0, cy + 5.5], [x1, cy], 2.2, LineCap::Round, head_col);

    el().size(width, height)
        .child(
            el().absolute(width * 0.5 - 14.0, cy - 14.0)
                .size(28.0, 28.0)
                .radial_gradient(
                    [0.5, 0.5],
                    14.0,
                    [
                        (0.0, rgba(0xFF, 0xA8, 0x38, glow_a)),
                        (1.0, rgba(0xFF, 0x9F, 0x2E, 0.0)),
                    ],
                ),
        )
        .child(canvas(s).size(width, height))
}

/// Interactive brushed-brass rotary knob with glowing amber/rust arc, tick marks,
/// vertical pointer drag (Shift for fine precision), double-click reset, and readout.
pub struct KnobSpec<'a> {
    pub id: ParamId,
    pub label: &'a str,
    pub diameter: f32,
    pub bipolar: bool,
    pub show_overload_rust: bool,
    pub hero: bool,
    pub always_show_value: bool,
}

pub fn brass_knob(state: &KazooyahUiState, spec: KnobSpec<'_>) -> El {
    let id = spec.id;
    let plain = state.params.get(id);
    let norm = id.normalize(plain).clamp(0.0, 1.0);
    let angle = (norm * 2.0 - 1.0) * KNOB_HALF_SWEEP;
    let active = state.dragging_param == Some(id) || state.hovered_param == Some(id);
    let show_val = active || spec.always_show_value;

    let d = spec.diameter;
    let ring_pad = if spec.hero { 11.0 } else { 8.5 };
    let box_sz = d + ring_pad * 2.0;
    let cx = box_sz * 0.5;
    let cy = box_sz * 0.5;
    let arc_r = d * 0.5 + if spec.hero { 5.5 } else { 4.2 };
    let tick_inner = arc_r + if spec.hero { 2.8 } else { 2.2 };
    let tick_outer = arc_r + if spec.hero { 5.6 } else { 4.2 };

    let is_hot = spec.show_overload_rust && plain > 0.90;
    let accent = if is_hot {
        RUST_OVERLOAD
    } else if spec.hero || active {
        AMBER_GLOW
    } else {
        BRASS_BRIGHT
    };

    let mut shape = Shape::new();
    // Subtle dark groove behind arc.
    shape = shape.stroke(
        arc_points(cx, cy, arc_r, -KNOB_HALF_SWEEP, KNOB_HALF_SWEEP, 28),
        if spec.hero { 3.2 } else { 2.4 },
        rgba(0x0D, 0x16, 0x19, 0.72),
    );
    // Faint brass tick marks around the perimeter.
    let tick_count = if spec.hero { 11 } else { 9 };
    for i in 0..tick_count {
        let t = i as f32 / (tick_count - 1) as f32;
        let a = (t * 2.0 - 1.0) * KNOB_HALF_SWEEP - FRAC_PI_2;
        let (sin, cos) = a.sin_cos();
        let lit = if spec.bipolar {
            let mid = 0.5;
            (t >= mid && t <= norm) || (t <= mid && t >= norm)
        } else {
            t <= norm + 0.01
        };
        let major = i == 0 || i == tick_count - 1 || i == tick_count / 2;
        let outer = if major { tick_outer + 0.8 } else { tick_outer };
        let col = if lit && spec.hero {
            AMBER_HOT
        } else if major {
            rgba(0xE0, 0xB2, 0x6D, 0.72)
        } else {
            rgba(0xC7, 0xBE, 0xAA, 0.34)
        };
        shape = shape.line(
            [cx + cos * tick_inner, cy + sin * tick_inner],
            [cx + cos * outer, cy + sin * outer],
            if major { 1.3 } else { 0.9 },
            LineCap::Round,
            col,
        );
    }

    // Active glowing value arc.
    let (a0, a1) = if spec.bipolar {
        (0.0, angle)
    } else {
        (-KNOB_HALF_SWEEP, angle)
    };
    if (a1 - a0).abs() > 0.02 {
        let pts = arc_points(cx, cy, arc_r, a0, a1, 24);
        // Soft wide halo.
        shape = shape.stroke(
            pts.clone(),
            if spec.hero { 6.5 } else { 4.6 },
            Color {
                a: if active || spec.hero { 0.28 } else { 0.16 },
                ..accent
            },
        );
        // Crisp foreground stroke.
        shape = shape.stroke(pts, if spec.hero { 3.0 } else { 2.3 }, accent);
    }

    // Special rust tick mark at 90% on Feedback so players see the self-oscillation zone.
    if spec.show_overload_rust {
        let norm_90 = id.normalize(0.90);
        let a90 = (norm_90 * 2.0 - 1.0) * KNOB_HALF_SWEEP - FRAC_PI_2;
        let (sin, cos) = a90.sin_cos();
        shape = shape.line(
            [cx + cos * (arc_r - 2.0), cy + sin * (arc_r - 2.0)],
            [cx + cos * (tick_outer + 1.0), cy + sin * (tick_outer + 1.0)],
            1.6,
            LineCap::Round,
            RUST_OVERLOAD,
        );
    }

    let dial = el()
        .key(format!("knob-{}", id.string_id()))
        .size(box_sz, box_sz)
        .cursor(Cursor::ResizeNs)
        .child(canvas(shape).size(box_sz, box_sz))
        .child(
            el().absolute(ring_pad, ring_pad)
                .size(d, d)
                .radius(d * 0.5)
                .box_shadow(Shadow {
                    x: 0.0,
                    y: if spec.hero { 4.0 } else { 2.5 },
                    blur: if spec.hero { 10.0 } else { 6.0 },
                    spread: 0.0,
                    color: rgba(0, 0, 0, 0.58),
                    inset: false,
                })
                .pixels_fit(&state.assets.knob_brass, SurfaceFit::Fit)
                .origin(0.5, 0.5)
                .rotate(angle),
        )
        .on_hover_change(move |s: &mut KazooyahUiState, hovered, tx| {
            if hovered {
                s.hovered_param = Some(id);
            } else if s.hovered_param == Some(id) {
                s.hovered_param = None;
            }
            tx.instant();
        })
        .on_double_press(move |s: &mut KazooyahUiState, tx: &mut rune::Tx| {
            let def = id.normalize(id.default_plain());
            s.emit_param_gesture_begin(id);
            s.set_param_normalized(id, def);
            s.emit_param_gesture_end(id);
            tx.instant();
        })
        .on_drag(move |s: &mut KazooyahUiState, drag: &mut Drag, tx| {
            match drag.phase {
                Phase::Down => {
                    let cur = s.params.get_normalized(id);
                    drag.data = cur;
                    s.dragging_param = Some(id);
                    s.hovered_param = Some(id);
                    s.emit_param_gesture_begin(id);
                }
                Phase::Move => {
                    let sensitivity = if drag.press_mods.shift { 420.0 } else { 150.0 };
                    let next = (drag.data - drag.dy / sensitivity).clamp(0.0, 1.0);
                    s.set_param_normalized(id, next);
                }
                Phase::Up => {
                    if drag.cancelled() {
                        s.set_param_normalized(id, drag.data);
                    }
                    if s.dragging_param == Some(id) {
                        s.dragging_param = None;
                    }
                    s.emit_param_gesture_end(id);
                }
            }
            tx.instant();
        });

    let label_col = if active {
        BRASS_BRIGHT
    } else {
        CREAM_INK
    };

    let readout = if spec.label.is_empty() && !active {
        el().size(0.0, 0.0)
    } else if show_val {
        el().h(13.0)
            .px(4.0)
            .radius(3.0)
            .fill(if active {
                rgba(0x10, 0x1D, 0x21, 0.92)
            } else {
                Color::TRANSPARENT
            })
            .border(
                if active { 0.7 } else { 0.0 },
                if active {
                    rgba(0xC8, 0x91, 0x4A, 0.65)
                } else {
                    Color::TRANSPARENT
                },
            )
            .center()
            .child(
                text(id.format_plain(plain))
                    .font(style_knob_value())
                    .color(if is_hot { RUST_OVERLOAD } else { BRASS_BRIGHT }),
            )
    } else {
        el().h(13.0)
            .center()
            .child(text(spec.label).font(style_knob_label()).color(label_col))
    };

    if spec.always_show_value && !active {
        col().items_center()
            .gap(1.0)
            .child(dial)
            .child(text(spec.label).font(style_knob_label()).color(label_col))
            .child(
                text(id.format_plain(plain))
                    .font(style_knob_value())
                    .color(BRASS_BRIGHT),
            )
    } else {
        col().items_center().gap(1.0).child(dial).child(readout)
    }
}

/// Vintage brushed-brass toggle bat switch for `KazooVoiceMode` (`POLY` / `MONO`).
pub fn voice_mode_toggle(state: &KazooyahUiState) -> El {
    let mono = VoiceMode::from_plain(state.params.get(ParamId::KazooVoiceMode)) == VoiceMode::MonoLegato;
    let lever_y = if mono { 16.0 } else { 4.0 };
    let lever_h = 22.0;

    let switch = el()
        .key("voice-mode-toggle")
        .size(30.0, 44.0)
        .radius(15.0)
        .gradient(rgb(0x46, 0x35, 0x22), rgb(0x1C, 0x15, 0x0E))
        .border(1.4, BRASS_MID)
        .shadow(2.0, 5.0, rgba(0, 0, 0, 0.55))
        .cursor(Cursor::Pointer)
        // Recessed toggle slot.
        .child(
            el().absolute(9.0, 7.0)
                .size(12.0, 30.0)
                .radius(6.0)
                .fill(rgb(0x10, 0x19, 0x1C))
                .border(0.8, rgba(0x00, 0x00, 0x00, 0.65)),
        )
        // Brushed-brass bat cap.
        .child(
            el().absolute(7.0, lever_y)
                .size(16.0, lever_h)
                .radius(8.0)
                .gradient(rgb(0xF0, 0xD2, 0x99), rgb(0x9A, 0x6B, 0x34))
                .border(1.0, rgba(0xFF, 0xEC, 0xC4, 0.45))
                .shadow(2.0, 4.0, rgba(0, 0, 0, 0.65)),
        )
        .on_press(|s: &mut KazooyahUiState, tx: &mut rune::Tx| {
            let cur = VoiceMode::from_plain(s.params.get(ParamId::KazooVoiceMode));
            let next = if cur == VoiceMode::Poly { 1.0 } else { 0.0 };
            s.emit_param_gesture_begin(ParamId::KazooVoiceMode);
            s.set_param_normalized(ParamId::KazooVoiceMode, next);
            s.emit_param_gesture_end(ParamId::KazooVoiceMode);
            tx.instant();
        });

    col()
        .items_center()
        .gap(3.0)
        .child(
            text("POLY")
                .font(style_pill_label())
                .color(if !mono { AMBER_HOT } else { CREAM_MUTED }),
        )
        .child(switch)
        .child(
            text("MONO")
                .font(style_pill_label())
                .color(if mono { AMBER_HOT } else { CREAM_MUTED }),
        )
}

/// 5-position brushed-brass rotary selector for `DelayHeadMode`.
pub fn head_mode_selector(state: &KazooyahUiState) -> El {
    let mode = HeadMode::from_plain(state.params.get(ParamId::DelayHeadMode));
    let idx = mode as usize;
    let short_labels = ["Short", "Long", "Dual", "Multi", "Ping-Pong"];

    let d = 31.0;
    let box_sz = 54.0;
    let cx = box_sz * 0.5;
    let cy = box_sz * 0.5 + 1.0;
    let dot_r = 21.0;
    let angles: [f32; 5] = [
        -118.0 * PI / 180.0,
        -59.0 * PI / 180.0,
        0.0,
        59.0 * PI / 180.0,
        118.0 * PI / 180.0,
    ];
    let knob_angle = angles[idx];

    let mut dial = el()
        .key("head-mode-selector")
        .size(box_sz, box_sz)
        .cursor(Cursor::Pointer)
        .child(
            el().absolute(cx - d * 0.5, cy - d * 0.5)
                .size(d, d)
                .radius(d * 0.5)
                .shadow(2.5, 6.0, rgba(0, 0, 0, 0.55))
                .pixels_fit(&state.assets.knob_brass, SurfaceFit::Fit)
                .origin(0.5, 0.5)
                .rotate(knob_angle),
        )
        .on_press(|s: &mut KazooyahUiState, tx: &mut rune::Tx| {
            let cur = HeadMode::from_plain(s.params.get(ParamId::DelayHeadMode)) as usize;
            let next = ((cur + 1) % 5) as f32 / 4.0;
            s.emit_param_gesture_begin(ParamId::DelayHeadMode);
            s.set_param_normalized(ParamId::DelayHeadMode, next);
            s.emit_param_gesture_end(ParamId::DelayHeadMode);
            tx.instant();
        });

    for (i, &a) in angles.iter().enumerate() {
        let ang = a - FRAC_PI_2;
        let px = cx + ang.cos() * dot_r - 3.25;
        let py = cy + ang.sin() * dot_r - 3.25;
        let lit = i == idx;
        dial = dial.child(
            el().key(format!("head-dot-{i}"))
                .absolute(px, py)
                .size(6.5, 6.5)
                .radius(3.25)
                .fill(if lit { AMBER_GLOW } else { rgba(0xC7, 0xBE, 0xAA, 0.25) })
                .border(0.8, if lit { AMBER_HOT } else { rgba(0x0D, 0x18, 0x1B, 0.8) })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut KazooyahUiState, tx: &mut rune::Tx| {
                    let next = i as f32 / 4.0;
                    s.emit_param_gesture_begin(ParamId::DelayHeadMode);
                    s.set_param_normalized(ParamId::DelayHeadMode, next);
                    s.emit_param_gesture_end(ParamId::DelayHeadMode);
                    tx.instant();
                }),
        );
    }

    col()
        .items_center()
        .gap(0.0)
        .child(dial)
        .child(
            text(format!("MODE · {}", short_labels[idx]))
                .font(style_knob_value())
                .color(BRASS_BRIGHT),
        )
}

/// Compact amber pilot toggle pill for `DelayEnabled`.
pub fn delay_enable_pill(state: &KazooyahUiState) -> El {
    let on = state.params.get(ParamId::DelayEnabled) >= 0.5;
    row()
        .key("delay-enable")
        .h(20.0)
        .px(7.0)
        .gap(5.0)
        .radius(10.0)
        .items_center()
        .fill(if on {
            rgba(0x46, 0x2F, 0x16, 0.90)
        } else {
            BEZEL_DEEP
        })
        .border(1.0, if on { AMBER_GLOW } else { BRASS_DARK })
        .cursor(Cursor::Pointer)
        .child(
            el().size(6.5, 6.5)
                .radius(3.25)
                .fill(if on { AMBER_HOT } else { rgba(0x6B, 0x5E, 0x4E, 0.55) }),
        )
        .child(
            text(if on { "ON" } else { "BYP" })
                .font(style_pill_label())
                .color(if on { CREAM_INK } else { CREAM_MUTED }),
        )
        .on_press(|s: &mut KazooyahUiState, tx: &mut rune::Tx| {
            let cur = s.params.get(ParamId::DelayEnabled) >= 0.5;
            let next = if cur { 0.0 } else { 1.0 };
            s.emit_param_gesture_begin(ParamId::DelayEnabled);
            s.set_param_normalized(ParamId::DelayEnabled, next);
            s.emit_param_gesture_end(ParamId::DelayEnabled);
            tx.instant();
        })
}

/// Compact stepper pill for `DelayBpmSync` (`Free`, `1/8`, `1/8T`, ...).
pub fn sync_division_pill(state: &KazooyahUiState) -> El {
    let div = SyncDivision::from_plain(state.params.get(ParamId::DelayBpmSync));
    let active = div != SyncDivision::Free;
    let label = if active {
        format!("SYNC {}", SyncDivision::LABELS[div as usize])
    } else {
        "FREE".to_string()
    };
    el().key("delay-sync-pill")
        .h(20.0)
        .px(7.0)
        .radius(10.0)
        .center()
        .fill(if active {
            rgba(0x46, 0x2F, 0x16, 0.90)
        } else {
            BEZEL_DEEP
        })
        .border(1.0, if active { BRASS_BRIGHT } else { BRASS_DARK })
        .cursor(Cursor::Pointer)
        .child(
            text(label)
                .font(style_pill_label())
                .color(if active { AMBER_HOT } else { CREAM_MUTED }),
        )
        .on_press(|s: &mut KazooyahUiState, tx: &mut rune::Tx| {
            let cur = SyncDivision::from_plain(s.params.get(ParamId::DelayBpmSync)) as usize;
            let next = ((cur + 1) % SyncDivision::LABELS.len()) as f32
                / (SyncDivision::LABELS.len() - 1) as f32;
            s.emit_param_gesture_begin(ParamId::DelayBpmSync);
            s.set_param_normalized(ParamId::DelayBpmSync, next);
            s.emit_param_gesture_end(ParamId::DelayBpmSync);
            tx.instant();
        })
}

/// Sleek recessed miniature 4-pole ladder low-pass frequency-response display.
pub fn filter_response_curve(cutoff_hz: f32, resonance: f32, fuzz: f32, w: f32, h: f32) -> El {
    let log_min = 60.0_f32.ln();
    let log_max = 20_000.0_f32.ln();
    let fc = cutoff_hz.clamp(200.0, 18_000.0);
    let q = (resonance * 0.96).clamp(0.0, 0.96);
    let drive = fuzz.clamp(0.0, 1.0);

    let steps = 56usize;
    let mut curve_pts = Vec::with_capacity(steps + 1);
    let mut fill_path = Path::new();
    let baseline = h - 3.0;
    let top_pad = 4.0;
    let usable_h = (baseline - top_pad).max(6.0);

    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let f = (log_min + u * (log_max - log_min)).exp();
        let ratio = (f / fc).max(1.0e-4);
        // Approximate 4-pole resonant ladder magnitude response in linear gain.
        let r2 = ratio * ratio;
        let denom = ((1.0 - r2).powi(2) + ((2.0 - 1.85 * q) * ratio).powi(2)).sqrt();
        let mag_2p = 1.0 / denom.max(0.18);
        let mag_4p = mag_2p * (1.0 / (1.0 + r2 * r2).sqrt());
        let db = 20.0 * mag_4p.max(1.0e-3).log10();
        // Map roughly -36 dB..+10 dB vertically.
        let norm_y = ((db + 34.0) / 44.0).clamp(0.0, 1.0);
        let x = 2.0 + u * (w - 4.0);
        let y = baseline - norm_y * usable_h;
        curve_pts.push([x, y]);
        fill_path = if i == 0 {
            fill_path.move_to([x, baseline]).line_to([x, y])
        } else {
            fill_path.line_to([x, y])
        };
    }
    fill_path = fill_path.line_to([w - 2.0, baseline]).close();

    let trace_col = Color {
        r: 1.0,
        g: 0.72 - 0.14 * drive,
        b: 0.28 - 0.10 * drive,
        a: 0.92,
    };
    let fill_col = Color {
        r: 1.0,
        g: 0.56 - 0.12 * drive,
        b: 0.18,
        a: 0.16 + 0.14 * drive,
    };

    let s = Shape::new()
        .line([2.0, h * 0.44], [w - 2.0, h * 0.44], 0.6, LineCap::Butt, rgba(0xC7, 0xBE, 0xAA, 0.14))
        .fill_path(&fill_path, fill_col)
        .stroke(curve_pts, 1.6, trace_col);

    el().size(w, h)
        .radius(4.0)
        .fill(BEZEL_INNER)
        .border(1.0, rgba(0x8D, 0x6B, 0x3B, 0.65))
        .child(canvas(s).size(w, h))
}
