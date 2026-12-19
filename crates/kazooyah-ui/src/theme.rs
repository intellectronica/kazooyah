//! Direction D ("Midnight Jazz Lounge") colour palette, typography, and layout geometry.

use rune::{Color, TextStyle};

pub const WINDOW_WIDTH: f32 = 1080.0;
pub const WINDOW_HEIGHT: f32 = 700.0;

// Structural layout metrics (logical points at 1080x700).
pub const CHEEK_W: f32 = 20.0;
pub const HEADER_H: f32 = 68.0;
pub const FACE_W: f32 = WINDOW_WIDTH - CHEEK_W * 2.0; // 1040.0
pub const FACE_H: f32 = 406.0; // y = 68..474
pub const RAIL_Y: f32 = HEADER_H + FACE_H; // 474.0
pub const RAIL_H: f32 = 26.0; // 474..500
pub const FELT_H: f32 = 5.0; // 495..500
pub const KEYBED_Y: f32 = RAIL_Y + RAIL_H; // 500.0
pub const KEYBED_H: f32 = WINDOW_HEIGHT - KEYBED_Y; // 200.0

// Three module bays inside the 1040x406 enamel faceplate (relative to faceplate origin).
pub const BAY_Y: f32 = 16.0;
pub const BAY_H: f32 = 374.0;
pub const BAY1_X: f32 = 18.0;
pub const BAY1_W: f32 = 326.0;
pub const BAY2_X: f32 = 370.0;
pub const BAY2_W: f32 = 276.0;
pub const BAY3_X: f32 = 672.0;
pub const BAY3_W: f32 = 350.0;

// Palette sampled directly from shipped textures and Direction D style guide.
pub const WALNUT_DARK: Color = rgb(0x3B, 0x20, 0x10);
pub const ENAMEL_BAY_TINT: Color = rgba(0x0D, 0x1E, 0x23, 0.34);
pub const ENAMEL_BAY_HEADER: Color = rgb(0x21, 0x40, 0x48);
pub const BEZEL_DEEP: Color = rgb(0x15, 0x25, 0x29);
pub const BEZEL_INNER: Color = rgba(0x0C, 0x16, 0x19, 0.86);

pub const BRASS_BRIGHT: Color = rgb(0xE0, 0xB2, 0x6D);
pub const BRASS_MID: Color = rgb(0xC8, 0x91, 0x4A);
pub const BRASS_DARK: Color = rgb(0x6B, 0x4E, 0x24);

pub const CREAM_INK: Color = rgb(0xF2, 0xE8, 0xD5);
pub const CREAM_MUTED: Color = rgb(0xC7, 0xBE, 0xAA);
pub const PARCHMENT_TOP: Color = rgb(0xF0, 0xE6, 0xCE);
pub const PARCHMENT_BOT: Color = rgb(0xDF, 0xD0, 0xB0);
pub const ESPRESSO_INK: Color = rgb(0x22, 0x18, 0x12);
pub const ESPRESSO_SOFT: Color = rgba(0x22, 0x18, 0x12, 0.62);

pub const AMBER_GLOW: Color = rgb(0xFF, 0x9F, 0x2E);
pub const AMBER_HOT: Color = rgb(0xFF, 0xD2, 0x78);
pub const RUST_OVERLOAD: Color = rgb(0xC8, 0x3E, 0x28);
pub const TAPE_RIBBON: Color = rgb(0x4A, 0x2D, 0x1C);
pub const TAPE_RIBBON_SHADE: Color = rgb(0x28, 0x16, 0x0C);
pub const FELT_STRIP: Color = rgb(0x6E, 0x2B, 0x22);

pub const KEY_SEAM: Color = rgb(0x17, 0x11, 0x0E);
pub const KEY_IVORY_TOP: Color = rgb(0xF7, 0xF0, 0xE0);
pub const KEY_IVORY_BOT: Color = rgb(0xE0, 0xD0, 0xAE);
pub const KEY_IVORY_ACTIVE_TOP: Color = rgb(0xFD, 0xE4, 0xAB);
pub const KEY_IVORY_ACTIVE_BOT: Color = rgb(0xE6, 0xB3, 0x5E);
pub const KEY_EBONY_TOP: Color = rgb(0x21, 0x1D, 0x1A);
pub const KEY_EBONY_BOT: Color = rgb(0x0D, 0x0B, 0x0A);
pub const KEY_EBONY_ACTIVE_TOP: Color = rgb(0x5E, 0x3C, 0x1D);
pub const KEY_EBONY_ACTIVE_BOT: Color = rgb(0x21, 0x14, 0x0B);

pub const MENU_BG: Color = rgb(0x0E, 0x1C, 0x20);
pub const MENU_ROW_ACTIVE: Color = rgba(0xFF, 0x9F, 0x2E, 0.22);

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: 1.0,
    }
}

pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

// Reusable text styles.
pub fn style_wordmark() -> TextStyle {
    TextStyle::new(30.0, 800.0).tracking(1.6)
}

pub fn style_bay_header() -> TextStyle {
    TextStyle::new(13.0, 700.0).tracking(1.8)
}

pub fn style_preset_name() -> TextStyle {
    TextStyle::new(14.5, 600.0).tracking(0.2)
}

pub fn style_knob_label() -> TextStyle {
    TextStyle::new(9.8, 600.0).tracking(0.8)
}

pub fn style_knob_value() -> TextStyle {
    TextStyle::new(9.2, 500.0).features("'tnum' 1")
}

pub fn style_pill_label() -> TextStyle {
    TextStyle::new(9.5, 600.0).tracking(0.7)
}

pub fn style_key_label() -> TextStyle {
    TextStyle::new(10.0, 600.0).tracking(0.4)
}

pub fn style_key_legend() -> TextStyle {
    TextStyle::new(9.5, 500.0)
}
