//! Embedded PNG textures and sprites decoded once into GPU-ready Rune [`Pixels`].

use rune::Pixels;

/// Decoded RGBA textures shared across renders via [`Pixels`] (internally ref-counted).
#[derive(Clone)]
pub struct UiAssets {
    pub bg_walnut: Pixels,
    pub bg_enamel: Pixels,
    pub kazoo: Pixels,
    pub ribbon_mic: Pixels,
    pub fuzz_tube_on: Pixels,
    pub fuzz_tube_off: Pixels,
    pub tape_reel: Pixels,
    pub tape_heads: Pixels,
    pub vu_face: Pixels,
    pub knob_brass: Pixels,
}

fn decode_png(bytes: &[u8], name: &str) -> Pixels {
    let (w, h, rgba) = rune::image::png_rgba_bytes(bytes)
        .unwrap_or_else(|| panic!("failed to decode embedded PNG asset: {name}"));
    Pixels::from_rgba(w, h, rgba)
}

impl UiAssets {
    /// Decodes all 10 embedded Direction D PNG assets from `assets/`.
    pub fn load() -> Self {
        Self {
            bg_walnut: decode_png(
                include_bytes!("../../../assets/bg-walnut.png"),
                "bg-walnut.png",
            ),
            bg_enamel: decode_png(
                include_bytes!("../../../assets/bg-enamel.png"),
                "bg-enamel.png",
            ),
            kazoo: decode_png(include_bytes!("../../../assets/kazoo.png"), "kazoo.png"),
            ribbon_mic: decode_png(
                include_bytes!("../../../assets/ribbon-mic.png"),
                "ribbon-mic.png",
            ),
            fuzz_tube_on: decode_png(
                include_bytes!("../../../assets/fuzz-tube.png"),
                "fuzz-tube.png",
            ),
            fuzz_tube_off: decode_png(
                include_bytes!("../../../assets/fuzz-tube-off.png"),
                "fuzz-tube-off.png",
            ),
            tape_reel: decode_png(
                include_bytes!("../../../assets/tape-reel.png"),
                "tape-reel.png",
            ),
            tape_heads: decode_png(
                include_bytes!("../../../assets/tape-heads.png"),
                "tape-heads.png",
            ),
            vu_face: decode_png(include_bytes!("../../../assets/vu-face.png"), "vu-face.png"),
            knob_brass: decode_png(
                include_bytes!("../../../assets/knob-brass.png"),
                "knob-brass.png",
            ),
        }
    }
}
