# Kazooyah

An expressive virtual kazoo instrument built in Rust with a [Rune](https://github.com/anomalyco/rune) UI.

![Kazooyah Midnight Jazz Lounge UI mockup](design/mockups/mockup_d_midnight_jazz_lounge.png)

## Signal Chain

1. **Close-miked Kazoo** — 8-voice polyphonic or mono-legato vocal hum exciter (glottal pulse, delayed vibrato, vocal formants, breath noise), 2× oversampled nonlinear mirliton buzzing membrane, 4-mode hollow tube resonator morphing from warm plastic toy to bright vintage brass, close-mic proximity warmth, preamp drive, and subtle room air.
2. **Warm, Slightly Fuzzy Low-Pass Filter** — 2× oversampled zero-delay feedback 4-pole analogue ladder filter with asymmetric soft-fuzz saturation, breath/envelope modulation, keytracking, and musical self-oscillation edge.
3. **Analogue Tape Delay** — multi-head stereo tape echo emulation (Single Short, Single Long, Dual Rhythmic, Multi-Head Lush, Stereo Ping-Pong) with Hermite interpolation, inertia-damped delay-time pitch swoops, dual-rate wow and flutter, tape saturation and age, head-bump warmth, optional tape hiss, and musical self-oscillation up to 110% feedback.

## Factory Presets

| Preset | Category | Character |
| --- | --- | --- |
| **Classic Brass Kazoo** | Classic | Vintage tin-brass buzz with warm ribbon mic proximity and light rhythmic echo. |
| **Plastic Pocket Buzz** | Classic | Cheerful damped toy kazoo with snappy articulation and tight slap echo. |
| **Velvet Tape Dub** | Tape Space | Rounded velvety hum sinking into dusty multi-head Space Echo washes. |
| **Warm Fuzzy Horn** | Lead | Expressive mono-legato lead with singing glide and juicy fuzz ladder saturation. |
| **Space Echo Mirliton** | Tape Space | Wide stereo ping-pong bouncing brass mirliton harmonics across worn tape. |
| **Lo-Fi Attic Hum** | Vintage | Nostalgic close-miked hum recorded onto wobbling aged oxide tape. |
| **Self-Oscillating Cloud** | Ambient | High-feedback tape bloom melting gentle hums into a warm evolving pad. |
| **Sub-Hum Bass Kazoo** | Bass | Thick mono-legato bass hum driven hard through preamp warmth and fuzzy low-pass. |
| **Chorus Dream Kazoo** | Ambient | Silky detuned multi-head shimmer turning a solo kazoo into an airy brass chorus. |

## Playing & Controls

- **Computer keyboard (2 octaves + top C, C3–C5 by default):**
  - Lower octave (C–B): `Z` `S` `X` `D` `C` `V` `G` `B` `H` `N` `J` `M`
  - Upper octave + top C: `Q` `2` `W` `3` `E` `R` `5` `T` `6` `Y` `7` `U` `I`
  - Octave shift (C1–C6): `[` or `-` (down), `]` or `=` (up)
  - Close menu / trim drawer, or panic (`AllNotesOff`): `Esc`
- **Mouse / pointer:**
  - Click and drag across the keybed for glissando; vertical click position controls breath velocity.
  - Drag rotary knobs vertically to adjust; hold `Shift` for fine precision; double-click any knob to reset to its default value.
  - Click the preset plate to open the in-tree preset browser, or use the arrows to step through presets.
  - Toggle `TRIM` in the top bar for secondary studio parameters.
- **MIDI input:** Supports Note On/Off, Pitch Bend, Mod Wheel (`CC1`), Breath/Expression (`CC2` / `CC11`), Channel/Poly Aftertouch, and All Sound/Notes Off (`CC120` / `CC123`). Incoming MIDI notes illuminate the on-screen keys in real time.

## Targets & Formats

- **Standalone:** macOS (`Kazooyah.app`), Windows (`kazooyah.exe`), Linux (`kazooyah`)
- **Plugins:** VST3 (`Kazooyah.vst3`), CLAP (`Kazooyah.clap`), macOS Audio Units AUv2 (`Kazooyah.component`, ID `aumu:Kzyh:KzYh`)

## Downloads & Releases

Prebuilt release archives for macOS (ARM64), Windows (x64), and Linux (x64) — along with `SHA256SUMS.txt` and per-platform `INSTALL.txt` instructions — are published on [GitHub Releases](https://github.com/intellectronica/kazooyah/releases).

To cut a new release, push a version tag:

```sh
git tag vX.Y.Z
git push origin vX.Y.Z
```

GitHub Actions (`.github/workflows/release.yml`) automatically builds, validates the macOS Audio Unit with `auval`, packages all three platforms, generates checksums, and attaches the archives to the release. You can also trigger the workflow manually via `workflow_dispatch` with a `tag` input.

## Building & Installing

Requires a current stable Rust toolchain (edition 2024; verified on `rustc 1.100.1`).

### macOS

```sh
cargo test --workspace
cargo build --workspace --release
cargo run -p xtask -- app --release --install
cargo run -p xtask -- -i --auv2-id aumu:Kzyh:KzYh target/release/libkazooyah_plugin.dylib
```

This installs:
- `~/Applications/Kazooyah.app`
- `~/Library/Audio/Plug-Ins/VST3/Kazooyah.vst3`
- `~/Library/Audio/Plug-Ins/CLAP/Kazooyah.clap`
- `~/Library/Audio/Plug-Ins/Components/Kazooyah.component`

Verify the Audio Unit with:

```sh
killall -9 AudioComponentRegistrar 2>/dev/null || true
auval -strict -v aumu Kzyh KzYh
```

> **macOS SDK troubleshooting:** If `xcrun` reports a missing Command Line Tools SDK path (for example when Xcode provides a newer SDK), set:
> ```sh
> export SDKROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk
> ```

### Windows

```powershell
cargo test --workspace
cargo build --workspace --release
cargo run -p xtask -- target/release/kazooyah_plugin.dll
```

Outputs `target/release/kazooyah.exe`, `target/release/Kazooyah.vst3`, and `target/release/Kazooyah.clap`. Pass `--vst3-folder` to `xtask` if you prefer a bundle directory rather than a single-file `.vst3`, or `-i` to install plugins to the standard Windows directories.

### Linux

Install system development and runtime libraries first (Debian/Ubuntu):

```sh
sudo apt-get update && sudo apt-get install -y \
  libasound2-dev libxkbcommon0 libwayland-client0 libxkbcommon-x11-0 \
  mesa-vulkan-drivers libgl-dev libx11-xcb-dev libxcb1-dev \
  libxcb-dri2-0-dev libxcb-icccm4-dev libxcursor-dev libxkbcommon-dev \
  libxcb-shape0-dev libxcb-xfixes0-dev
```

Then build and bundle:

```sh
cargo test --workspace
cargo build --workspace --release
cargo run -p xtask -- target/release/libkazooyah_plugin.so
```

Outputs `target/release/kazooyah`, `target/release/Kazooyah.vst3`, and `target/release/Kazooyah.clap`. Pass `-i` to install plugins to `~/.clap` and `~/.vst3`.

## Workspace Layout

- `crates/kazooyah-dsp` — pure-Rust, real-time-safe audio engine, 27-parameter table, lock-free metering/event bridges, and 9 factory presets.
- `crates/kazooyah-ui` — Rune user interface, embedded PNG artwork, live animations, rotary knobs, preset browser, and playable 2-octave keyboard.
- `crates/kazooyah-standalone` — standalone host using `cpal` audio output and `midir` MIDI input.
- `crates/kazooyah-plugin` — CLAP, VST3, and AUv2 plugin wrapper built with `nih-plug`, `clap-wrapper`, and `rune::embed::LayerHost`.
- `xtask` — cross-platform bundling and local macOS install helper.
- `design/` & `assets/` — visual style guide, UI mockups, and production PNG textures.

## Contributing

This repository does not accept pull requests or external contributions, though opening a GitHub issue for bug reports, feedback, or ideas is welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for details (and [AGENTS.md](AGENTS.md) for internal repository conventions).

## Licence

Dedicated to the public domain under [CC0 1.0 Universal](LICENSE) by Eleanor Berger <eleanor@intellectronica.net> ([Creative Commons CC0](https://wiki.creativecommons.org/CC0)).
