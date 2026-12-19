# Kazooyah

An expressive virtual kazoo instrument built in Rust with a [Rune](https://github.com/anomalyco/rune) UI.

## Signal Chain

1. **Close-miked Kazoo** — expressive vocal hum exciter, nonlinear mirliton buzzing membrane, resonant body morphing (warm plastic to bright vintage brass), and close-mic preamp colour.
2. **Warm, Slightly Fuzzy Low-Pass Filter** — zero-delay feedback 4-pole analogue-style low-pass filter with soft-fuzz saturation.
3. **Analogue Tape Delay** — multi-head stereo tape echo emulation with inertia-damped delay time sweeps, wow and flutter, tape saturation and age, head-bump warmth, and musical self-oscillation.

## Targets

- **Platforms:** macOS, Windows, and Linux
- **Formats:**
  - Standalone app (playable via computer keyboard, mouse, and MIDI)
  - VST3 plugin
  - macOS Audio Units (AUv2)

## Planned Workspace Layout

- `crates/kazooyah-dsp` — pure-Rust, real-time-safe audio engine, parameter definitions, lock-free metering bridge, and presets.
- `crates/kazooyah-ui` — Rune user interface, animated tape reels, VU meter, kazoo excitation visuals, and playable keyboard.
- `crates/kazooyah-standalone` — standalone desktop host with audio output and MIDI input.
- `crates/kazooyah-plugin` — VST3 and macOS Audio Units (AUv2) plugin wrapper.

The root `Cargo.toml` starts with an empty workspace while the initial crates and architecture research are completed.

## Contributing

See [AGENTS.md](AGENTS.md) for workflow rules, British English conventions, and real-time audio safety requirements.
