# Kazooyah Visual Style Guide

**Status:** Approved art direction — ready for `crates/kazooyah-ui` implementation in Rune.
**Chosen Concept:** **Direction D — Midnight Jazz Lounge** ([`design/mockups/mockup_d_midnight_jazz_lounge.png`](mockups/mockup_d_midnight_jazz_lounge.png)).
**Component Sheet:** [`design/mockups/element_study_sheet.png`](mockups/element_study_sheet.png).

---

## 1. Visual Direction & Rationale

Four full-window concept directions were explored at 3:2 landscape proportions:

| Mockup | Concept | Strengths | Weaknesses |
|---|---|---|---|
| **A** | [Sunlit Walnut & Cream Enamel](mockups/mockup_a_walnut_enamel.png) | Classic Arturia-like warmth, high daytime legibility, lovely brass porthole tube. | Bright cream canvas reduces the drama of glowing filaments, amber VU lighting, and active-key highlights. |
| **B** | [Storybook Terracotta & Muted Teal](mockups/mockup_b_storybook_terracotta_teal.png) | Very playful and whimsical, strong character and warmth. | Extra kazoo prop crowds the left bay; leans slightly too cartoon-like for long studio sessions. |
| **C** | [Retro-Modern Mustard, Coral & Slate](mockups/mockup_c_retro_modern_mustard.png) | Crisp modern clarity and distinct per-stage colour coding. | Hardware illustrations feel flatter and less charming/heirloom than A and D. |
| **D ★** | **[Midnight Jazz Lounge](mockups/mockup_d_midnight_jazz_lounge.png)** | **Unmatched emotional charm and tactile depth.** Treats the humble kazoo like a revered late-night boutique studio legend. Dark petrol-teal enamel makes the glowing amber vacuum tube, backlit VU meter, brushed brass reels, and active key highlights genuinely sing. | Requires careful contrast discipline (solved with warm cream silkscreen typography `#F2E8D5` and antique brass borders `#C8914A`). |

**Why Direction D wins:**
1. **Joyful contrast:** Pairing an engraved heirloom brass kazoo and Art Deco ribbon microphone with a dark walnut and petrol-teal analogue chassis is immediately memorable, funny, and inviting.
2. **Superior live animation readability:** Additive warm tungsten glows (fuzz filament, amber signal-flow arrows, VU backlight, active key felt edge) pop far more cleanly against matte dark petrol-teal (`#294C56` / `#1A3F48`) than on pale cream.
3. **Unmistakable left-to-right signal flow:** Three clearly framed brass-etched bays — **KAZOO & MIC → WARM FUZZ LPF → ANALOGUE TAPE DELAY** — guide the eye straight across the sound path above a full-width playable two-octave keyboard.
4. **Zero-hassle asset integration:** All hardware sprites were extracted cleanly with unmixed alpha against `#FF00FF` chroma magenta and zero pink halos. Rotational sprites (`tape-reel.png`, `knob-brass.png`) are centred to sub-pixel precision.

> **British English Note:** Use British English across all shipped UI copy (for example, `ANALOGUE TAPE DELAY` rather than `ANALOG TAPE DELAY`). The raw AI-generated concept image `mockup_d_midnight_jazz_lounge.png` says `ANALOG`; implement `ANALOGUE TAPE DELAY` in Rune.

---

## 2. Colour Palette

Sampled directly from the shipped PNG textures (`bg-walnut.png`, `bg-enamel.png`) and verified assets for guaranteed visual cohesion:

### Primary Surfaces
| Token | Hex | Usage |
|---|---|---|
| `walnut.dark` | `#3B2010` | Side-cheek outer vignette, deep recesses, header edge shadow |
| `walnut.mid` | `#4B2C19` | Header bar base tone (textured via `bg-walnut.png`) |
| `walnut.light` | `#5B3926` | Upper walnut highlight grain |
| `enamel.dark` | `#1A3F48` | Bay interior subtle recessed tint (`rgba(15, 28, 32, 0.28)` over `bg-enamel.png`) |
| `enamel.mid` | `#294C56` | Main petrol-teal chassis midpoint (textured via `bg-enamel.png`) |
| `enamel.light` | `#3D5C65` | Subtle upper sheen on chassis enamel |
| `bezel.deep` | `#182A2E` | Recessed tray fill under knobs, mode chips, and keybed well |

### Metal, Trim & Typography
| Token | Hex | Usage |
|---|---|---|
| `brass.bright` | `#E0B26D` | Wordmark, active labels, hero highlight ticks, brass bezel highlights |
| `brass.mid` | `#C8914A` | Bay border rules (1.5 px), divider lines, knob indicator arc base |
| `brass.dark` | `#7A5526` | Subtle engraved trim shadows, inactive ticks |
| `copper.mid` | `#B87248` | Tape head accent echo, secondary highlight rings |
| `cream.ink` | `#F2E8D5` | Primary silkscreen typography, control labels, preset text on dark |
| `cream.muted` | `#C7BEAA` | Secondary trim labels, units, inactive mode labels |
| `espresso.ink` | `#221812` | Preset dropdown text, VU scale marks, knob outer fluted rim |

### Glowing Live Accents & Keyboard
| Token | Hex | Usage |
|---|---|---|
| `amber.glow` | `#FF9F2E` | Fuzz filament halo, active knob arc, pulsing signal-flow arrows |
| `amber.hot` | `#FFD278` | Peak tube core highlight, pressed-key indicator dot/glow |
| `rust.overload` | `#A82E1C` | VU overload arc (`0` to `+3 dB`), feedback >90% warning ring |
| `key.ivory` | `#EFE5CF` | Unpressed natural (white) key face (gradient `#F7F0E0` → `#E3D4B4`) |
| `key.ivory.active` | `#F9DFAB` | Pressed natural key tint with warm `#FF9F2E` top-edge glow |
| `key.ebony` | `#23201E` | Unpressed sharp/flat (black) key body with subtle `#4B433B` bevel |
| `key.ebony.active` | `#4A331E` | Pressed sharp/flat key with `#FF9F2E` rim highlight |
| `felt.strip` | `#6E2B22` | Classic muted burgundy felt strip tucked above the keybed beneath the brass rail |

---

## 3. Typography Hierarchy

Load a clean classic serif for display/heritage identity paired with a crisp humanist sans for silkscreen control labels (bundled or macOS/cross-platform fallbacks via Rune's `families` spec):

| Role | Style | Size (logical px) | Tracking | Colour |
|---|---|---|---|---|
| **Wordmark** (`KAZOOYAH`) | Bold flared serif / retro display (e.g. Georgia Bold / Fraunces) | `30 px` | `+0.06em` | `brass.bright` (`#E0B26D`) with subtle `1 px` `#221812` drop |
| **Bay Headers** (`KAZOO & MIC`, `WARM FUZZ LPF`, `ANALOGUE TAPE DELAY`) | Semibold uppercase sans | `14 px` | `+0.14em` | `cream.ink` (`#F2E8D5`) interrupting top brass bay border |
| **Preset Readout** | Medium sans | `14 px` | `0.00em` | `espresso.ink` (`#221812`) on cream pill `#E9DEC4` |
| **Knob Labels** (`CUTOFF`, `BUZZ`, `TIME`, etc.) | Medium/Semibold uppercase sans | `10.5 px` | `+0.08em` | `cream.ink` (`#F2E8D5`) |
| **Knob Value Readout** (hover / dragging / active pill) | Regular tabular sans / mono | `10 px` | `+0.02em` | `brass.bright` (`#E0B26D`) |
| **Secondary / Trim Labels** | Regular uppercase sans | `9.5 px` | `+0.08em` | `cream.muted` (`#C7BEAA`) |
| **Key Octave Markers** (`C3`, `C4`, `C5`) | Semibold sans | `10 px` | `+0.04em` | `espresso.ink` @ 55% opacity (`#2218128C`) |

---

## 4. Window Dimensions & Layout Grid

Target logical window size: **`1080 × 700 px`** (minimum resizable size `960 × 620 px`; aspect ~1.54:1). Scale artwork cleanly at 2× HiDPI via Rune's `Pixels`.

```text
+-----------------------------------------------------------------------------+ y = 0
| [W]   KAZOOYAH          [ <  Classic Brass Kazoo  > ]   (o) MIDI   MASTER   | Header (68 px)
+-----------------------------------------------------------------------------+ y = 68
| [W] +--- KAZOO & MIC ---+  +--- WARM FUZZ LPF ---+  +- ANALOGUE TAPE DELAY -+
|     |                   |  |                     |  |                       |
|     |  [kazoo]  [mic]   |->|   [fuzz-tube cage]  |->|  [reel L]   [reel R]  | Main Bay Row
|     |                   |  |                     |  |      [tape-heads]     | (406 px)
|     |  Knobs + Toggle   |  |   Reso [CUTOFF] Fzz |  |   [VU Meter]  [Mode]  |
|     |  + sub-trim row   |  |   Env   Keytrack    |  |   Time Fdbk Mix Wow   |
|     +-------------------+  +---------------------+  +-----------------------+
+-----------------------------------------------------------------------------+ y = 474
| [W] === brass keybed rail (C3 / C4 / C5 etched) + burgundy felt strip ===== | Rail (26 px)
| [W] | C3 | D3 | E3 | F3 | G3 | A3 | B3 | C4 | D4 | E4 | F4 | G4 | A4 | B4 | C5| Keyboard (200 px)
+-----------------------------------------------------------------------------+ y = 700
```

### Exact Pixel Regions (1080 × 700 Logical Grid)
- **Walnut Side Cheeks `[W]`:** Left `x = 0..20` (`w = 20`), Right `x = 1060..1080` (`w = 20`), full height `0..700`, textured with `bg-walnut.png` and inner `2 px` dark shadow + `1 px` brass fillet.
- **Top Header Bar:** `x = 20..1060` (`w = 1040`), `y = 0..68` (`h = 68`), textured with `bg-walnut.png`, bottom `2 px` `brass.mid` rule.
  - Wordmark `KAZOOYAH`: `x = 42`, vertically centred.
  - Preset Selector Pill: `x = 340..690` (`w = 350`, `h = 36`), rounded `18 px`, recessed brass bezel framing warm cream bar `#E9DEC4`, `<` / `>` step buttons, click opens preset dropdown overlay with all 9 `PRESETS`.
  - Voice/MIDI Status LED: `x = 716`, `12 px` warm amber dome lamp (`active_voices > 0` lights it bright `amber.hot`).
  - `TRIM` toggle pill (optional compact toggle for expanding secondary fine-tune parameters inside bays, OR render them always cleanly in a compact bottom row — see Section 5): `x = 780..860`.
  - Master Output Knob (`output.gain_db`): centre `(990, 34)`, diameter `48 px` using `knob-brass.png`.
- **Main Enamel Faceplate:** `x = 20..1060` (`w = 1040`), `y = 68..474` (`h = 406`), filled with `bg-enamel.png`.
- **Three Module Bays** (outer margin `20 px`, inter-bay gap `24 px` for glowing amber signal-flow arrows `→`):
  1. **Bay 1 — `KAZOO & MIC`:** `x = 40..366` (`w = 326`), `y = 86..456` (`h = 370`), corner radius `12 px`, `1.5 px` `brass.mid` border.
     - Hero art zone `y = 108..280`:
       - `kazoo.png` on left (`x = 56..230`, `y = 132..248`, `Fit`), angled toward mic.
       - `ribbon-mic.png` on right (`x = 238..330`, `y = 114..272`, `Fit`).
     - Control zone `y = 286..446`.
  2. **Signal-flow Arrow 1 → 2:** centred at `(378, 250)`, width `16 px`, pulses amber with `kazoo_membrane`.
  3. **Bay 2 — `WARM FUZZ LPF`:** `x = 390..666` (`w = 276`), `y = 86..456` (`h = 370`), corner radius `12 px`, `1.5 px` `brass.mid` border.
     - Hero art zone `y = 108..276`:
       - `fuzz-tube-off.png` (base) + `fuzz-tube.png` (overlaid with `.live_opacity(&fuzz_glow)`), `168 × 168 px`, centred at `(528, 192)`.
     - Control zone `y = 282..446`.
  4. **Signal-flow Arrow 2 → 3:** centred at `(678, 250)`, width `16 px`, pulses amber with `fuzz_glow` / audio peak.
  5. **Bay 3 — `ANALOGUE TAPE DELAY`:** `x = 690..1040` (`w = 350`), `y = 86..456` (`h = 370`), corner radius `12 px`, `1.5 px` `brass.mid` border.
     - Tape Deck art zone `y = 108..264`:
       - Left reel `tape-reel.png`: `118 × 118 px`, centred at `(802, 174)`.
       - Right reel `tape-reel.png`: `118 × 118 px`, centred at `(928, 174)`.
       - `tape-heads.png`: `190 × 45 px`, centred at `(865, 240)` beneath the gap between reels.
       - Programmatic thin magnetic tape segments (`2 px` `#3C261A`) linking left reel bottom-outer tangent → left roller → head bridge → right roller → right reel bottom-outer tangent.
     - Meter & Mode row `y = 274..358`:
       - `vu-face.png`: `164 × 86 px`, at `x = 716..880`, `y = 274..360`.
       - Delay `ON/OFF` toggle + `HEADS` 5-way rotary/pill selector + `SYNC` dropdown pill at `x = 896..1024`, `y = 278..356`.
     - Knob row `y = 370..446`.
- **Brass Keybed Rail & Felt Strip:** `x = 20..1060` (`w = 1040`), `y = 474..500` (`h = 26`).
  - Brushed antique brass bar (`#8D6B3B` → `#C8914A` → `#6B4E24`) etched with `C3`, `C4`, `C5` directly above the corresponding white keys.
  - Bottom `5 px` (`y = 495..500`) burgundy felt strip `#6E2B22`.
- **Playable 2-Octave Keyboard (C3 to C5 — MIDI notes 48..=72):**
  - `x = 20..1060` (`w = 1040`), `y = 500..700` (`h = 200`).
  - Render **programmatically in Rune** (never from a static bitmap) for mathematically exact spacing, crisp HiDPI bevels, and accurate hit-testing:
    - **15 white keys:** C3, D3, E3, F3, G3, A3, B3, C4, D4, E4, F4, G4, A4, B4, C5 — each width `1040 / 15 ≈ 69.33 px`, height `200 px`, `1.5 px` gap in `#1F1814`, corner radius `3 px` bottom.
    - **10 black keys:** C#3, D#3, F#3, G#3, A#3, C#4, D#4, F#4, G#4, A#4 — width `~42 px` (`0.61 × white_w`), height `124 px` (`0.62 × white_h`), accurately centred over the white-key seams (`0.5` offset with slight authentic piano asymmetry optional).
    - Labels `C3`, `C4`, `C5` placed at bottom centre of MIDI notes 48, 60, and 72.
    - Support mouse click, drag glissando across keys, and computer keyboard playing (e.g. home row `A S D F G H J K` with sharps `W E T Y U`).

---

## 5. Control Mapping (All 27 `kazooyah-dsp` Parameters)

Every single parameter in `crates/kazooyah-dsp/src/params.rs` maps cleanly to its bay. Hero controls are immediately visible in the main layout matching Mockup D; secondary finesse controls sit neatly in a compact **Fine Trim strip** at the bottom of Bays 1 & 3 (or behind a crisp brass `MORE` / `TRIM` toggle drawer if preferred so the default view stays ultra-clean):

### Header Bar (Output)
| Control | `ParamId` | Label | Style |
|---|---|---|---|
| Master Gain knob | `OutputGainDb` | `MASTER` | Large `48 px` `knob-brass.png`, `-24..+12 dB`, amber arc |

### Bay 1 — `KAZOO & MIC`
**Hero Row (always visible):**
| Control | `ParamId` | Label | Style |
|---|---|---|---|
| Body knob | `KazooBody` | `BODY` | `44 px` `knob-brass.png` (`Plastic ↔ Brass`) |
| Buzz knob | `KazooBuzz` | `BUZZ` | `44 px` `knob-brass.png` |
| Vibrato knob | `KazooVibrato` | `VIBRATO` | `44 px` `knob-brass.png` |
| Mic Warmth knob | `KazooMicWarmth` | `MIC` | `44 px` `knob-brass.png` |
| Voice Mode toggle | `KazooVoiceMode` | `MONO` | Vintage brushed-brass bat toggle / pill (`Poly` / `Mono Legato`) |
| Glide knob | `KazooGlide` | `GLIDE` | `32 px` compact `knob-brass.png` |

**Secondary Trim Row (compact `28 px` mini-knobs or `TRIM` drawer):**
- `KazooBreath` (`BREATH`), `KazooVowel` (`VOWEL`), `KazooAttack` (`ATTACK`), `KazooRelease` (`RELEASE`), `KazooPreampDrive` (`PREAMP`), `KazooAirRoom` (`AIR`).

### Bay 2 — `WARM FUZZ LPF`
All 5 filter parameters are always visible (matches Mockup D identically):
| Control | `ParamId` | Label | Style |
|---|---|---|---|
| Cutoff hero knob | `FilterCutoff` | `CUTOFF` | Hero `72 px` `knob-brass.png` with bright `amber.glow` outer arc & tick ring |
| Resonance knob | `FilterResonance` | `RESONANCE` | `42 px` `knob-brass.png` |
| Fuzz Drive knob | `FilterFuzz` | `FUZZ` | `42 px` `knob-brass.png` (arc shifts warm amber → copper at high drive) |
| Breath→Cutoff knob | `FilterEnvAmount` | `ENV AMT` | `42 px` bipolar `knob-brass.png` (centre-zero arc) |
| Keytrack knob | `FilterKeytrack` | `KEYTRACK` | `42 px` `knob-brass.png` |

### Bay 3 — `ANALOGUE TAPE DELAY`
**Hero Controls (always visible):**
| Control | `ParamId` | Label | Style |
|---|---|---|---|
| Delay Time knob | `DelayTimeMs` | `TIME` | `42 px` `knob-brass.png` (`30 ms..1.20 s`) |
| Feedback knob | `DelayFeedback` | `FEEDBACK` | `42 px` `knob-brass.png` (arc turns `rust.overload` `#A82E1C` past `90%` up to `110%`!) |
| Mix knob | `DelayMix` | `MIX` | `42 px` `knob-brass.png` |
| Wow & Flutter knob | `DelayWowFlutter` | `WOW` | `42 px` `knob-brass.png` |
| Tape Age knob | `DelayTapeAge` | `AGE` | `42 px` `knob-brass.png` |
| Head Mode selector | `DelayHeadMode` | `MODE` | 5-stop brass rotary/pill selector (`Short`, `Long`, `Dual`, `Multi`, `Ping-Pong`) |
| Delay On/Off | `DelayEnabled` | `ON` | Small amber pilot lamp / toggle above mode selector |

**Secondary Trim (compact inside Bay 3):**
- `DelayBpmSync` (`SYNC`: `Free`, `1/8`, `1/8T`, `1/8D`, `1/4`, `1/4T`, `1/4D`, `1/2`).
- `DelayHiss` (`HISS`: subtle `28 px` trim knob).

---

## 6. Live Animation Specifications (60 fps via Rune `Live<T>`)

All live motion binds directly to `kazooyah_dsp::MeterSnapshot` inside `AppSpec::poll` using `Tx::live_only()` so the view tree never rebuilds during playback:

1. **Vibrating Kazoo & Mirliton Shimmer (`kazoo.png`):**
   - Source: `meters.kazoo_membrane` (`0.0..=1.0`).
   - Transform: high-frequency subtle micro-offset (`±1.8 px` X/Y pseudo-noise driven by time phase × `kazoo_membrane`) + subtle tilt (`±0.018 rad`).
   - Turret shimmer: soft elliptical `amber.hot` halo ring positioned over the kazoo's circular membrane turret (~`(0.41, 0.30)` normalised inside `kazoo.png`), opacity `kazoo_membrane * 0.45`.
2. **Signal-Flow Arrows (Bay 1→2 and Bay 2→3):**
   - Arrow 1 opacity/glow tracks `0.35 + 0.65 * meters.kazoo_membrane`.
   - Arrow 2 opacity/glow tracks `0.35 + 0.65 * meters.fuzz_glow.max(meters.peak_l.max(meters.peak_r))`.
3. **Fuzz Vacuum Tube Filament Glow (`fuzz-tube-off.png` + `fuzz-tube.png`):**
   - Base layer: `fuzz-tube-off.png` at opacity `1.0`.
   - Lit layer: `fuzz-tube.png` at `.live_opacity` = `smooth(0.18 + 0.82 * meters.fuzz_glow.clamp(0.0, 1.0))`.
   - Ambient backlight halo behind the cage: soft radial `amber.glow` (`#FF9F2E`) shape pulsing from `0.06` (idle heater warmth) up to `0.48` (hot driven fuzz).
4. **Spinning Brass Tape Reels (×2 `tape-reel.png`):**
   - Source: `meters.tape_speed` (nominal `~1.0`, shifts smoothly during inertia-damped delay-time pitch swoops!) + `meters.tape_wobble`.
   - Stop/idle: if `DelayEnabled == false`, gently coast velocity down to `0.0`.
   - Rotation: `.origin(0.5, 0.5).live_rotation(&reel_angle)`. Increment `reel_angle` by `dt * 1.45 * speed_factor` radians/sec (counter-clockwise for classic transport feel; add tiny `0.015 * tape_wobble` flutter modulation).
5. **Bouncing Vintage Analog VU Needle (`vu-face.png`):**
   - Asset `vu-face.png` intentionally has **no needle**.
   - Pivot point in normalised coordinates of `vu-face.png`: **`(0.50, 0.91)`** (matches the top centre of the dark bottom pivot cap).
   - Needle graphic: crisp tapered dark-espresso pointer (`#1D1410`, base width `2.6 px`, tip `0.9 px`, subtle `#A82E1C` tip accent optional, length `~0.68 × vu_height`) with `.origin(0.5, 1.0)`.
   - Angle mapping: `-47°` (`-0.82 rad`, rest at `-20 dB`) to `+46°` (`+0.80 rad`, peak at `+3 dB`), with `0 dB` sitting at `+14°` (`+0.24 rad`).
   - Source: `meters.tape_vu` (smoothed with `Spring::new(0.18, 0.12)` for authentic analog mechanical ballistics).
6. **Rotary Knobs (`knob-brass.png`):**
   - `.origin(0.5, 0.5).live_rotation` mapped linearly from normalised parameter `[0.0, 1.0]` to **`[-135°, +135°]`** (`[-2.356, +2.356] rad`), where `0.5` points straight up at 12 o'clock matching the engraved notch.
   - Outer active arc drawn programmatically (`2.5 px` `amber.glow`, or `rust.overload` when `DelayFeedback > 0.90`).
7. **Active Keyboard Keys:**
   - Source: `meters.is_note_active(midi_note)` (MIDI `48..=72`).
   - Active white key: subtle vertical press shift (`+1.5 px`), tint shifts to `key.ivory.active` (`#F9DFAB`), warm `amber.glow` top strip beneath the burgundy felt.
   - Active black key: subtle shift (`+1.5 px`), top face brightens to `key.ebony.active` (`#4A331E`) with crisp `1 px` `amber.glow` border.

---

## 7. Shipped Asset Inventory (`/assets/`)

All assets are real optimised PNG files generated via Gemini `gemini-3-pro-image`, chroma-keyed with unmixed alpha against `#FF00FF`, edge-despilled, verified on both checkerboard and petrol-teal backgrounds, and scaled for crisp HiDPI 2× rendering:

| Filename | Pixels | Format | Size | Centred Pivot / Notes |
|---|---|---|---|---|
| `bg-walnut.png` | `1024 × 576` | RGB PNG | 869 KB | Seamless mid-century dark espresso walnut veneer tile (header bar & side cheeks). |
| `bg-enamel.png` | `1080 × 720` | RGB PNG | 1,192 KB | Matte powder-coated dark petrol-teal steel chassis micro-grain texture. |
| `kazoo.png` | `768 × 459` | RGBA PNG | 299 KB | Engraved vintage brass kazoo with riveted mirliton turret (transparent cutout). |
| `ribbon-mic.png` | `343 × 768` | RGBA PNG | 304 KB | Art Deco brushed-brass ribbon microphone on round desk stand (transparent cutout). |
| `fuzz-tube.png` | `512 × 512` | RGBA PNG | 433 KB | Glowing warm-amber vacuum tube in brass cage (pixel-registered with `fuzz-tube-off.png`). |
| `fuzz-tube-off.png` | `512 × 512` | RGBA PNG | 409 KB | Unlit smoked-glass vacuum tube state for smooth live crossfade. |
| `tape-reel.png` | `512 × 512` | RGBA PNG | 335 KB | Symmetrical 3-spoke brass reel with transparent cutouts; centroid `(255.5, 255.5)` (0.0 px error). |
| `tape-heads.png` | `768 × 180` | RGBA PNG | 138 KB | Copper/brass magnetic head bridge with guide rollers & tape strip. |
| `vu-face.png` | `768 × 405` | RGBA PNG | 343 KB | Brushed-brass backlit VU meter dial (**no needle**); exact Georgia Bold scale `-20..+3 dB`, pivot `(0.50, 0.91)`. |
| `knob-brass.png` | `256 × 256` | RGBA PNG | 86 KB | Radial brushed-brass rotary cap + fluted espresso skirt; 12 o'clock notch; centroid `(127.5, 127.5)`. |

### Design Archive (`/design/mockups/`)
- `mockup_a_walnut_enamel.png` (`1440 × 960`) — Concept A
- `mockup_b_storybook_terracotta_teal.png` (`1440 × 960`) — Concept B
- `mockup_c_retro_modern_mustard.png` (`1440 × 960`) — Concept C
- `mockup_d_midnight_jazz_lounge.png` (`1440 × 960`) — **Chosen Concept D**
- `element_study_sheet.png` (`1440 × 960`) — Composite component sheet rendered from the real shipped PNG assets
