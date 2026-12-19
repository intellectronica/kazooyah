//! Lock-free metering bridge from the audio thread to a 60 fps UI.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8, Ordering};

/// Plain copyable telemetry snapshot consumed by the UI each animation frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct MeterSnapshot {
    pub peak_l: f32,
    pub peak_r: f32,
    pub rms_l: f32,
    pub rms_r: f32,
    /// Mirliton membrane excitation energy in `[0.0, 1.0]`.
    pub kazoo_membrane: f32,
    /// Fuzz and ladder-feedback saturation intensity in `[0.0, 1.0]`.
    pub fuzz_glow: f32,
    /// Tape return VU level (roughly `[0.0, 1.5]`, `1.0` ≈ 0 VU).
    pub tape_vu: f32,
    /// Tape feedback loop energy in `[0.0, 1.0]` for self-oscillation glow.
    pub tape_feedback_energy: f32,
    /// Effective tape reel speed multiplier (nominal `1.0`).
    pub tape_speed: f32,
    /// Instantaneous wow/flutter wobble in `[-1.0, 1.0]`.
    pub tape_wobble: f32,
    /// Number of currently sounding voices (`0..=8`).
    pub active_voices: u8,
    /// Bitmask of active MIDI notes `0..=127` (word `note >> 6`, bit `note & 63`).
    pub active_notes: [u64; 2],
}

impl MeterSnapshot {
    #[inline(always)]
    pub fn is_note_active(&self, note: u8) -> bool {
        let word = (note >> 6) as usize;
        if word >= 2 {
            return false;
        }
        (self.active_notes[word] & (1_u64 << (note & 63))) != 0
    }
}

/// Atomic metering store written exclusively on the audio thread and read on the UI thread.
pub struct MeterState {
    peak_l: AtomicU32,
    peak_r: AtomicU32,
    rms_l: AtomicU32,
    rms_r: AtomicU32,
    kazoo_membrane: AtomicU32,
    fuzz_glow: AtomicU32,
    tape_vu: AtomicU32,
    tape_feedback_energy: AtomicU32,
    tape_speed: AtomicU32,
    tape_wobble: AtomicU32,
    active_voices: AtomicU8,
    active_notes_lo: AtomicU64,
    active_notes_hi: AtomicU64,
}

impl MeterState {
    pub fn new() -> Self {
        Self {
            peak_l: AtomicU32::new(0.0_f32.to_bits()),
            peak_r: AtomicU32::new(0.0_f32.to_bits()),
            rms_l: AtomicU32::new(0.0_f32.to_bits()),
            rms_r: AtomicU32::new(0.0_f32.to_bits()),
            kazoo_membrane: AtomicU32::new(0.0_f32.to_bits()),
            fuzz_glow: AtomicU32::new(0.0_f32.to_bits()),
            tape_vu: AtomicU32::new(0.0_f32.to_bits()),
            tape_feedback_energy: AtomicU32::new(0.0_f32.to_bits()),
            tape_speed: AtomicU32::new(1.0_f32.to_bits()),
            tape_wobble: AtomicU32::new(0.0_f32.to_bits()),
            active_voices: AtomicU8::new(0),
            active_notes_lo: AtomicU64::new(0),
            active_notes_hi: AtomicU64::new(0),
        }
    }

    #[inline(always)]
    pub fn store(&self, snap: &MeterSnapshot) {
        self.peak_l.store(snap.peak_l.to_bits(), Ordering::Relaxed);
        self.peak_r.store(snap.peak_r.to_bits(), Ordering::Relaxed);
        self.rms_l.store(snap.rms_l.to_bits(), Ordering::Relaxed);
        self.rms_r.store(snap.rms_r.to_bits(), Ordering::Relaxed);
        self.kazoo_membrane
            .store(snap.kazoo_membrane.to_bits(), Ordering::Relaxed);
        self.fuzz_glow
            .store(snap.fuzz_glow.to_bits(), Ordering::Relaxed);
        self.tape_vu
            .store(snap.tape_vu.to_bits(), Ordering::Relaxed);
        self.tape_feedback_energy
            .store(snap.tape_feedback_energy.to_bits(), Ordering::Relaxed);
        self.tape_speed
            .store(snap.tape_speed.to_bits(), Ordering::Relaxed);
        self.tape_wobble
            .store(snap.tape_wobble.to_bits(), Ordering::Relaxed);
        self.active_voices
            .store(snap.active_voices, Ordering::Relaxed);
        self.active_notes_lo
            .store(snap.active_notes[0], Ordering::Relaxed);
        self.active_notes_hi
            .store(snap.active_notes[1], Ordering::Relaxed);
    }

    #[inline(always)]
    pub fn snapshot(&self) -> MeterSnapshot {
        MeterSnapshot {
            peak_l: f32::from_bits(self.peak_l.load(Ordering::Relaxed)),
            peak_r: f32::from_bits(self.peak_r.load(Ordering::Relaxed)),
            rms_l: f32::from_bits(self.rms_l.load(Ordering::Relaxed)),
            rms_r: f32::from_bits(self.rms_r.load(Ordering::Relaxed)),
            kazoo_membrane: f32::from_bits(self.kazoo_membrane.load(Ordering::Relaxed)),
            fuzz_glow: f32::from_bits(self.fuzz_glow.load(Ordering::Relaxed)),
            tape_vu: f32::from_bits(self.tape_vu.load(Ordering::Relaxed)),
            tape_feedback_energy: f32::from_bits(
                self.tape_feedback_energy.load(Ordering::Relaxed),
            ),
            tape_speed: f32::from_bits(self.tape_speed.load(Ordering::Relaxed)),
            tape_wobble: f32::from_bits(self.tape_wobble.load(Ordering::Relaxed)),
            active_voices: self.active_voices.load(Ordering::Relaxed),
            active_notes: [
                self.active_notes_lo.load(Ordering::Relaxed),
                self.active_notes_hi.load(Ordering::Relaxed),
            ],
        }
    }

    pub fn reset(&self) {
        self.store(&MeterSnapshot {
            tape_speed: 1.0,
            ..MeterSnapshot::default()
        });
    }
}

impl Default for MeterState {
    fn default() -> Self {
        Self::new()
    }
}
