//! Programmatic 2-octave playable keyboard with drag glissando, vertical velocity,
//! incoming MIDI active highlights, octave shifting, and computer keyboard legends.

use kazooyah_dsp::NoteEvent;
use rune::{Cursor, Drag, El, Phase, Shadow, el, text};

use crate::KazooyahUiState;
use crate::theme::*;

/// Semitone offsets of the 15 natural (white) keys across two octaves + top C.
const WHITE_SEMITONES: [u8; 15] = [0, 2, 4, 5, 7, 9, 11, 12, 14, 16, 17, 19, 21, 23, 24];

/// Black key semitone offset and its white-key seam index (`seam` between white `seam-1` and `seam`).
const BLACK_KEYS: [(u8, f32); 10] = [
    (1, 0.96),
    (3, 2.04),
    (6, 3.95),
    (8, 5.00),
    (10, 6.05),
    (13, 7.96),
    (15, 9.04),
    (18, 10.95),
    (20, 12.00),
    (22, 13.05),
];

/// Subtle keycap legend printed on each semitone offset `0..=24`.
pub const SEMITONE_LEGENDS: [&str; 25] = [
    "Z", "S", "X", "D", "C", "V", "G", "B", "H", "N", "J", "M", "Q", "2", "W", "3", "E", "R", "5",
    "T", "6", "Y", "7", "U", "I",
];

/// Maps a lowercase ASCII keyboard character to a semitone offset `0..=24` above `base_note`.
pub fn key_char_to_semitone(ch: char) -> Option<u8> {
    match ch.to_ascii_lowercase() {
        'z' => Some(0),
        's' => Some(1),
        'x' => Some(2),
        'd' => Some(3),
        'c' => Some(4),
        'v' => Some(5),
        'g' => Some(6),
        'b' => Some(7),
        'h' => Some(8),
        'n' => Some(9),
        'j' => Some(10),
        'm' => Some(11),
        'q' => Some(12),
        '2' => Some(13),
        'w' => Some(14),
        '3' => Some(15),
        'e' => Some(16),
        'r' => Some(17),
        '5' => Some(18),
        't' => Some(19),
        '6' => Some(20),
        'y' => Some(21),
        '7' => Some(22),
        'u' => Some(23),
        'i' => Some(24),
        _ => None,
    }
}

/// Formats MIDI note number `12 * (oct + 1)` as e.g. `"C3"`.
pub fn note_name_c(midi_note: u8) -> String {
    let octave = (midi_note as i32 / 12) - 1;
    format!("C{octave}")
}

/// Hit-tests local `(x, y)` inside the `FACE_W × KEYBED_H` keyboard bed.
/// Returns `(midi_note, velocity)` where lower vertical clicks produce stronger breath velocity.
pub fn hit_test_keyboard(x: f32, y: f32, base_note: u8) -> Option<(u8, f32)> {
    if !(0.0..=FACE_W).contains(&x) || !(0.0..=KEYBED_H).contains(&y) {
        return None;
    }
    let white_w = FACE_W / WHITE_SEMITONES.len() as f32;
    let black_w = white_w * 0.60;
    let black_h = KEYBED_H * 0.61;

    // Check black keys first since they sit above white keys.
    if y <= black_h {
        for &(semi, seam) in &BLACK_KEYS {
            let bx = seam * white_w - black_w * 0.5;
            if x >= bx && x <= bx + black_w {
                let vel = (0.38 + 0.62 * (y / black_h)).clamp(0.35, 1.0);
                return Some((base_note.saturating_add(semi), vel));
            }
        }
    }

    let wi = ((x / white_w).floor() as usize).min(WHITE_SEMITONES.len() - 1);
    let semi = WHITE_SEMITONES[wi];
    let vel = (0.36 + 0.64 * (y / KEYBED_H)).clamp(0.35, 1.0);
    Some((base_note.saturating_add(semi), vel))
}

/// Renders the brass keybed rail with `OCT -/+`, etched `C` markers, and burgundy felt strip.
pub fn keybed_rail(state: &KazooyahUiState) -> El {
    let white_w = FACE_W / WHITE_SEMITONES.len() as f32;
    let c0_x = white_w * 0.5;
    let c1_x = white_w * 7.5;
    let c2_x = white_w * 14.5;

    let mut rail = el()
        .size(FACE_W, RAIL_H)
        .gradient(rgb(0xB8, 0x8F, 0x52), rgb(0x6E, 0x4E, 0x24))
        .border_sides([1.5, 0.0, 0.0, 0.0], rgb(0xE8, 0xC6, 0x88))
        // Burgundy felt strip resting cleanly over the top edge of the keys.
        .child(
            el().absolute(0.0, RAIL_H - FELT_H)
                .size(FACE_W, FELT_H)
                .gradient(rgb(0x4E, 0x1D, 0x17), FELT_STRIP),
        )
        // Etched brass octave markers centred above C keys.
        .child(
            el().absolute(c0_x - 20.0, 2.0)
                .size(40.0, 17.0)
                .center()
                .child(text(note_name_c(state.base_note)).font(style_key_label()).color(ESPRESSO_SOFT)),
        )
        .child(
            el().absolute(c1_x - 20.0, 2.0)
                .size(40.0, 17.0)
                .center()
                .child(
                    text(note_name_c(state.base_note.saturating_add(12)))
                        .font(style_key_label())
                        .color(ESPRESSO_SOFT),
                ),
        )
        .child(
            el().absolute(c2_x - 20.0, 2.0)
                .size(40.0, 17.0)
                .center()
                .child(
                    text(note_name_c(state.base_note.saturating_add(24)))
                        .font(style_key_label())
                        .color(ESPRESSO_SOFT),
                ),
        );

    // Compact octave shift controls on the far left of the rail.
    let oct_btn = |key: &'static str, label: &'static str, delta: i8, enabled: bool| {
        el().key(key)
            .size(22.0, 15.0)
            .radius(3.0)
            .fill(if enabled {
                rgba(0x22, 0x18, 0x12, 0.72)
            } else {
                rgba(0x22, 0x18, 0x12, 0.28)
            })
            .border(0.8, rgba(0xE0, 0xB2, 0x6D, if enabled { 0.7 } else { 0.25 }))
            .center()
            .cursor(if enabled { Cursor::Pointer } else { Cursor::Default })
            .child(
                text(label)
                    .font(style_pill_label())
                    .color(if enabled { CREAM_INK } else { rgba(0xF2, 0xE8, 0xD5, 0.35) }),
            )
            .on_press(move |s: &mut KazooyahUiState, tx: &mut rune::Tx| {
                s.shift_octave(delta);
                tx.instant();
            })
    };

    rail = rail.child(
        el().absolute(78.0, 5.0)
            .child(
                rune::row()
                    .gap(4.0)
                    .items_center()
                    .child(oct_btn("oct-down", "−", -1, state.base_note > 24))
                    .child(text("OCT").font(style_pill_label()).color(ESPRESSO_INK))
                    .child(oct_btn("oct-up", "+", 1, state.base_note < 84)),
            ),
    );

    // Subtle key-legend toggle pill on the far right of the rail.
    let legends_on = state.show_key_legends;
    rail = rail.child(
        el().key("toggle-legends")
            .absolute(FACE_W - 70.0, 3.0)
            .size(56.0, 15.0)
            .radius(3.0)
            .fill(if legends_on {
                rgba(0x22, 0x18, 0x12, 0.78)
            } else {
                rgba(0x22, 0x18, 0x12, 0.36)
            })
            .border(0.8, rgba(0xE0, 0xB2, 0x6D, if legends_on { 0.75 } else { 0.3 }))
            .center()
            .cursor(Cursor::Pointer)
            .child(
                text("KEYS")
                    .font(style_pill_label())
                    .color(if legends_on { AMBER_HOT } else { CREAM_INK }),
            )
            .on_press(|s: &mut KazooyahUiState, tx: &mut rune::Tx| {
                s.show_key_legends = !s.show_key_legends;
                tx.instant();
            }),
    );

    rail
}

/// Renders the playable 2-octave ivory & ebony keyboard bed.
pub fn keyboard_bed(state: &KazooyahUiState) -> El {
    let white_w = FACE_W / WHITE_SEMITONES.len() as f32;
    let black_w = white_w * 0.60;
    let black_h = KEYBED_H * 0.61;
    let base = state.base_note;

    let mut bed = el()
        .key("keyboard-bed")
        .size(FACE_W, KEYBED_H)
        .fill(KEY_SEAM)
        .cursor(Cursor::Pointer)
        .on_drag(|s: &mut KazooyahUiState, drag: &mut Drag, tx| {
            match drag.phase {
                Phase::Down | Phase::Move => {
                    if let Some((note, vel)) = hit_test_keyboard(drag.x, drag.y, s.base_note) {
                        if s.mouse_note != Some(note) {
                            if let Some(prev) = s.mouse_note.take() {
                                s.push_note_event(NoteEvent::NoteOff { note: prev });
                            }
                            s.mouse_note = Some(note);
                            s.push_note_event(NoteEvent::NoteOn {
                                note,
                                velocity: vel,
                            });
                            tx.instant();
                        }
                    } else if let Some(prev) = s.mouse_note.take() {
                        s.push_note_event(NoteEvent::NoteOff { note: prev });
                        tx.instant();
                    }
                }
                Phase::Up => {
                    if let Some(prev) = s.mouse_note.take() {
                        s.push_note_event(NoteEvent::NoteOff { note: prev });
                        tx.instant();
                    }
                }
            }
        });

    // Natural (white) keys.
    for (i, &semi) in WHITE_SEMITONES.iter().enumerate() {
        let note = base.saturating_add(semi);
        let active = state.is_note_lit(note);
        let press_y = if active { 2.0 } else { 0.0 };
        let x = i as f32 * white_w + 0.8;
        let w = white_w - 1.6;
        let h = KEYBED_H - 2.0 - press_y;

        let mut key_el = el()
            .absolute(x, press_y)
            .size(w, h)
            .corners([0.0, 0.0, 4.0, 4.0])
            .gradient(
                if active {
                    KEY_IVORY_ACTIVE_TOP
                } else {
                    KEY_IVORY_TOP
                },
                if active {
                    KEY_IVORY_ACTIVE_BOT
                } else {
                    KEY_IVORY_BOT
                },
            )
            .border_sides(
                [0.0, 0.5, 2.0, 0.5],
                if active {
                    AMBER_GLOW
                } else {
                    rgba(0xA6, 0x94, 0x74, 0.65)
                },
            );

        // Subtle warm amber felt glow at the top of active keys.
        if active {
            key_el = key_el.child(
                el().absolute(0.0, 0.0)
                    .size(w, 8.0)
                    .gradient(rgba(0xFF, 0x9F, 0x2E, 0.62), rgba(0xFF, 0x9F, 0x2E, 0.0)),
            );
        } else {
            // Subtle shadow tucked under the burgundy felt strip.
            key_el = key_el.child(
                el().absolute(0.0, 0.0)
                    .size(w, 10.0)
                    .gradient(rgba(0x16, 0x0C, 0x06, 0.34), rgba(0x16, 0x0C, 0x06, 0.0)),
            );
        }

        // Bottom C3/C4/C5 etched labels + optional computer keycap legend.
        if semi == 0 || semi == 12 || semi == 24 {
            key_el = key_el.child(
                el().absolute(0.0, h - 24.0)
                    .size(w, 18.0)
                    .center()
                    .child(
                        text(note_name_c(note))
                            .font(style_key_label())
                            .color(if active { ESPRESSO_INK } else { ESPRESSO_SOFT }),
                    ),
            );
        }
        if state.show_key_legends {
            key_el = key_el.child(
                el().absolute(0.0, h - 42.0)
                    .size(w, 14.0)
                    .center()
                    .child(
                        text(SEMITONE_LEGENDS[semi as usize])
                            .font(style_key_legend())
                            .color(rgba(0x22, 0x18, 0x12, if active { 0.85 } else { 0.38 })),
                    ),
            );
        }

        bed = bed.child(key_el);
    }

    // Sharp/flat (black) keys drawn cleanly on top.
    for &(semi, seam) in &BLACK_KEYS {
        let note = base.saturating_add(semi);
        let active = state.is_note_lit(note);
        let press_y = if active { 2.0 } else { 0.0 };
        let bx = seam * white_w - black_w * 0.5;
        let bh = black_h - press_y;

        let mut key_el = el()
            .absolute(bx, press_y)
            .size(black_w, bh)
            .corners([0.0, 0.0, 4.0, 4.0])
            .gradient(
                if active {
                    KEY_EBONY_ACTIVE_TOP
                } else {
                    KEY_EBONY_TOP
                },
                if active {
                    KEY_EBONY_ACTIVE_BOT
                } else {
                    KEY_EBONY_BOT
                },
            )
            .border(
                if active { 1.3 } else { 0.9 },
                if active {
                    AMBER_GLOW
                } else {
                    rgba(0x5B, 0x50, 0x45, 0.55)
                },
            )
            .box_shadow(Shadow {
                x: 0.0,
                y: if active { 2.0 } else { 6.0 },
                blur: if active { 4.0 } else { 9.0 },
                spread: 0.0,
                color: rgba(0, 0, 0, 0.72),
                inset: false,
            })
            // Glossy dark ebony top face with crisp lower chamfer bevel.
            .child(
                el().absolute(3.0, 2.0)
                    .size(black_w - 6.0, bh - 16.0)
                    .radius(2.0)
                    .gradient(
                        rgba(0xFF, 0xF0, 0xDC, if active { 0.14 } else { 0.09 }),
                        rgba(0x00, 0x00, 0x00, 0.25),
                    ),
            )
            .child(
                el().absolute(2.0, bh - 14.0)
                    .size(black_w - 4.0, 2.0)
                    .radius(1.0)
                    .fill(rgba(0xFF, 0xE8, 0xCA, if active { 0.28 } else { 0.14 })),
            );

        if state.show_key_legends {
            key_el = key_el.child(
                el().absolute(0.0, bh - 22.0)
                    .size(black_w, 14.0)
                    .center()
                    .child(
                        text(SEMITONE_LEGENDS[semi as usize])
                            .font(style_key_legend())
                            .color(if active {
                                AMBER_HOT
                            } else {
                                rgba(0xF2, 0xE8, 0xD5, 0.44)
                            }),
                    ),
            );
        }

        bed = bed.child(key_el);
    }

    bed
}
