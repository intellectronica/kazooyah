//! Expressive 8-voice kazoo instrument (vocal hum exciter, 2x oversampled mirliton
//! buzzing membrane, hollow tube modal resonator, close-mic warmth, and subtle air room).

use std::f32::consts::TAU;

use crate::dsp_math::{
    asymmetric_tube, equal_power_pan, midi_to_hz, mirliton_buzz, sanitize, Biquad, OnePoleLp,
    Smoother, XorShift32,
};
use crate::params::{ParamSnapshot, VoiceMode};

pub const MAX_VOICES: usize = 8;
const HELD_STACK_CAP: usize = 16;

// Early-reflection prime-ish tap delays in milliseconds for intimate close-air ambience.
const AIR_BUF_MAX_LEN: usize = 8192; // ~42 ms at 192 kHz

#[derive(Clone, Copy, Debug)]
struct BreathEnv {
    stage: EnvStage,
    level: f32,
    puff: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EnvStage {
    Idle,
    Attack,
    Sustain,
    Release,
}

impl Default for BreathEnv {
    fn default() -> Self {
        Self {
            stage: EnvStage::Idle,
            level: 0.0,
            puff: 0.0,
        }
    }
}

impl BreathEnv {
    fn note_on(&mut self, retrigger_puff: bool) {
        self.stage = EnvStage::Attack;
        if retrigger_puff {
            self.puff = 1.0;
        }
    }

    fn note_off(&mut self) {
        if self.stage != EnvStage::Idle {
            self.stage = EnvStage::Release;
        }
    }

    fn reset(&mut self) {
        self.stage = EnvStage::Idle;
        self.level = 0.0;
        self.puff = 0.0;
    }

    #[inline(always)]
    fn is_idle(&self) -> bool {
        self.stage == EnvStage::Idle
    }

    #[inline(always)]
    fn next(&mut self, attack_coeff: f32, release_coeff: f32, puff_decay: f32) -> (f32, f32) {
        match self.stage {
            EnvStage::Idle => {
                self.level = 0.0;
                self.puff = 0.0;
            }
            EnvStage::Attack => {
                self.level += attack_coeff * (1.0 - self.level);
                if self.level >= 0.992 {
                    self.level = 1.0;
                    self.stage = EnvStage::Sustain;
                }
            }
            EnvStage::Sustain => {
                self.level += attack_coeff * (1.0 - self.level);
            }
            EnvStage::Release => {
                self.level += release_coeff * (0.0 - self.level);
                if self.level < 0.0004 {
                    self.level = 0.0;
                    self.stage = EnvStage::Idle;
                }
            }
        }
        self.puff *= puff_decay;
        if self.puff < 1.0e-4 {
            self.puff = 0.0;
        }
        (sanitize(self.level), sanitize(self.puff))
    }
}

/// Output from a single audio-rate step of the kazoo engine.
#[derive(Clone, Copy, Debug, Default)]
pub struct KazooFrame {
    pub left: f32,
    pub right: f32,
    /// Instantaneous mirliton membrane excitation energy `[0, 1]`.
    pub membrane_energy: f32,
    /// Aggregate breath/envelope level `[0, 1]` used for filter breath modulation.
    pub breath_env: f32,
    /// Weighted active MIDI note for filter keytracking.
    pub keytrack_note: f32,
    pub active_voices: u8,
    pub active_notes: [u64; 2],
}

#[derive(Clone)]
struct KazooVoice {
    active: bool,
    held: bool,
    note: u8,
    velocity: f32,
    age: u64,
    current_note: f32,
    target_note: f32,
    glottal_phase: f32,
    vibrato_phase: f32,
    vibrato_fade: f32,
    drift_phase_a: f32,
    drift_phase_b: f32,
    env: BreathEnv,
    rng: XorShift32,
    breath_bp: Biquad,
    breath_lp: OnePoleLp,
    formant_1: Biquad,
    formant_2: Biquad,
    formant_3: Biquad,
    // 2x oversampled membrane resonator and anti-aliasing low-pass.
    membrane_bp: Biquad,
    membrane_decim_lp: OnePoleLp,
    membrane_prev_in: f32,
    // 4-mode hollow kazoo tube cavity.
    tube_modes: [Biquad; 4],
    filter_update_counter: u8,
    pan_l: f32,
    pan_r: f32,
    // Subtle per-voice physical tolerances.
    pitch_detune_cents: f32,
    tube_detune: f32,
}

impl KazooVoice {
    fn new(index: usize, sample_rate: f32) -> Self {
        let seed = 0x9E37_79B9_u32.wrapping_mul((index as u32) + 1) ^ 0xA511_E9B3;
        let pan_spread = if index == 0 {
            0.0
        } else {
            ((index as f32 / (MAX_VOICES - 1) as f32) * 2.0 - 1.0) * 0.24
        };
        let (pan_l, pan_r) = equal_power_pan(pan_spread);
        let detune_table = [0.0, -3.2, 2.8, -1.7, 3.6, -2.4, 1.5, -0.9];
        let tube_table = [1.0, 0.985, 1.018, 0.992, 1.012, 0.978, 1.024, 1.006];

        let mut voice = Self {
            active: false,
            held: false,
            note: 60,
            velocity: 0.0,
            age: 0,
            current_note: 60.0,
            target_note: 60.0,
            glottal_phase: (index as f32) * 0.13,
            vibrato_phase: (index as f32) * 0.77,
            vibrato_fade: 0.0,
            drift_phase_a: (index as f32) * 1.13,
            drift_phase_b: (index as f32) * 2.39,
            env: BreathEnv::default(),
            rng: XorShift32::new(seed),
            breath_bp: Biquad::default(),
            breath_lp: OnePoleLp::new(4_200.0, sample_rate),
            formant_1: Biquad::default(),
            formant_2: Biquad::default(),
            formant_3: Biquad::default(),
            membrane_bp: Biquad::default(),
            membrane_decim_lp: OnePoleLp::new(sample_rate * 0.40, sample_rate * 2.0),
            membrane_prev_in: 0.0,
            tube_modes: [Biquad::default(); 4],
            filter_update_counter: 0,
            pan_l,
            pan_r,
            pitch_detune_cents: detune_table[index % detune_table.len()],
            tube_detune: tube_table[index % tube_table.len()],
        };
        voice.set_sample_rate(sample_rate);
        voice
    }

    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.breath_bp.set_bandpass(2_250.0, 0.9, sample_rate);
        self.breath_lp.set_cutoff(4_600.0, sample_rate);
        self.membrane_decim_lp
            .set_cutoff((sample_rate * 0.41).min(18_500.0), sample_rate * 2.0);
        self.update_resonators(0.5, 0.5, 60.0, sample_rate);
    }

    fn reset(&mut self) {
        self.active = false;
        self.held = false;
        self.env.reset();
        self.vibrato_fade = 0.0;
        self.membrane_prev_in = 0.0;
        self.breath_bp.reset();
        self.breath_lp.reset();
        self.formant_1.reset();
        self.formant_2.reset();
        self.formant_3.reset();
        self.membrane_bp.reset();
        self.membrane_decim_lp.reset();
        for m in &mut self.tube_modes {
            m.reset();
        }
    }

    fn trigger(&mut self, note: u8, velocity: f32, age: u64, legato_glide: bool) {
        let was_active = self.active && !self.env.is_idle();
        self.active = true;
        self.held = true;
        self.note = note;
        self.velocity = velocity.clamp(0.05, 1.0);
        self.age = age;
        self.target_note = note as f32;
        if !(legato_glide && was_active) {
            self.current_note = note as f32;
            self.vibrato_fade = 0.0;
            self.env.note_on(true);
        } else {
            self.env.note_on(false);
        }
        self.filter_update_counter = 0;
    }

    fn update_resonators(&mut self, vowel: f32, body: f32, note: f32, sample_rate: f32) {
        // Dual/triple vocal formants morphing between closed "hmm" and rounded "doo".
        let f1 = 305.0 + vowel * 85.0;
        let f2 = 940.0 - vowel * 195.0;
        let f3 = 2_250.0 + vowel * 320.0;
        self.formant_1.set_bandpass(f1, 2.8, sample_rate);
        self.formant_2.set_bandpass(f2, 3.6, sample_rate);
        self.formant_3.set_bandpass(f3, 4.2, sample_rate);

        // Mirliton membrane tracks note pitch loosely inside its natural buzzing range.
        let f0 = midi_to_hz(note);
        let mem_freq = (f0 * (1.28 + 0.55 * body)).clamp(290.0, (sample_rate * 0.36).min(3_800.0));
        let mem_q = 1.6 + body * 1.4;
        self.membrane_bp
            .set_bandpass(mem_freq, mem_q, sample_rate * 2.0);

        // Hollow tube cavity resonances: plastic (damped, warmer) <-> vintage brass (bright, ringing).
        let freqs = [
            (410.0 + body * 145.0) * self.tube_detune,
            (960.0 + body * 380.0) * self.tube_detune,
            (1_760.0 + body * 860.0) * self.tube_detune,
            (2_750.0 + body * 1_350.0) * self.tube_detune,
        ];
        let qs = [
            2.1 + body * 1.8,
            2.6 + body * 2.4,
            2.9 + body * 3.1,
            2.4 + body * 3.4,
        ];
        for (i, mode) in self.tube_modes.iter_mut().enumerate() {
            mode.set_bandpass(freqs[i], qs[i], sample_rate);
        }
    }

    /// Evaluates a band-limited Rosenberg-style glottal pulse with subtle edge softening.
    #[inline(always)]
    fn glottal_pulse(phase: f32, vowel: f32) -> f32 {
        let tp = 0.40 + 0.05 * (1.0 - vowel); // Peak opening phase.
        let te = 0.72 - 0.05 * vowel; // Return/closing phase.
        let raw = if phase < tp {
            let t = phase / tp;
            0.5 * (1.0 - (std::f32::consts::PI * t).cos())
        } else if phase < te {
            let t = (phase - tp) / (te - tp);
            (0.5 * std::f32::consts::PI * t).cos()
        } else {
            // Soft exponential-like return to zero keeps harmonics warm and human.
            let t = (phase - te) / (1.0 - te).max(0.05);
            -0.08 * (std::f32::consts::PI * t).sin() * (1.0 - t)
        };
        // Remove DC bias roughly so resonator stays centred.
        raw - 0.28
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn process(
        &mut self,
        sample_rate: f32,
        buzz: f32,
        body: f32,
        breath_amount: f32,
        vowel: f32,
        vibrato_amount: f32,
        attack_coeff: f32,
        release_coeff: f32,
        puff_decay: f32,
        glide_coeff: f32,
        pitch_bend_semitones: f32,
        mod_wheel: f32,
        breath_cc: f32,
        aftertouch: f32,
    ) -> (f32, f32, f32, f32) {
        if !self.active {
            return (0.0, 0.0, 0.0, 0.0);
        }

        let (env, puff) = self.env.next(attack_coeff, release_coeff, puff_decay);
        if self.env.is_idle() {
            self.active = false;
            self.held = false;
            return (0.0, 0.0, 0.0, 0.0);
        }

        // Smooth pitch glide.
        self.current_note += glide_coeff * (self.target_note - self.current_note);

        // Organic slow pitch drift (~±4 cents) keeps sustained hums alive.
        let sr = sample_rate.max(8_000.0);
        self.drift_phase_a = (self.drift_phase_a + 0.31 / sr).fract();
        self.drift_phase_b = (self.drift_phase_b + 0.67 / sr).fract();
        let drift_cents = (self.drift_phase_a * TAU).sin() * 2.7
            + (self.drift_phase_b * TAU).sin() * 1.9
            + self.rng.next_bipolar() * 0.25;

        // Delayed vibrato (~190 ms fade-in), boosted by mod wheel and aftertouch.
        self.vibrato_fade = (self.vibrato_fade + 1.0 / (0.19 * sr)).min(1.0);
        let vib_rate = 5.15 + 0.35 * (self.drift_phase_a * TAU).sin();
        self.vibrato_phase = (self.vibrato_phase + vib_rate / sr).fract();
        let vib_depth_semitones =
            (vibrato_amount * 0.28 * self.vibrato_fade + mod_wheel * 0.42 + aftertouch * 0.22)
                .clamp(0.0, 0.75);
        let vib_mod = (self.vibrato_phase * TAU).sin() * vib_depth_semitones;

        let total_note = self.current_note
            + pitch_bend_semitones
            + vib_mod
            + (self.pitch_detune_cents + drift_cents) * 0.01;
        let f0 = midi_to_hz(total_note).clamp(40.0, sr * 0.35);

        self.glottal_phase = (self.glottal_phase + f0 / sr).fract();

        // Update formant/membrane/tube filters every 8 samples to stay light on CPU.
        if self.filter_update_counter == 0 {
            self.update_resonators(vowel, body, self.current_note, sr);
        }
        self.filter_update_counter = (self.filter_update_counter + 1) & 7;

        // Velocity + breath CC + aftertouch sculpt both loudness and membrane buzz drive.
        let pressure = (self.velocity * 0.78 + 0.22)
            * breath_cc.clamp(0.05, 1.0)
            * (1.0 + aftertouch * 0.35)
            * env;

        // 1) Vocal hum exciter: glottal pulse + soft breath air + initial consonant puff.
        let glottal = Self::glottal_pulse(self.glottal_phase, vowel);
        let white = self.rng.next_bipolar();
        let air_raw = self.breath_lp.process(self.breath_bp.process(white));
        let air = air_raw * (breath_amount * 0.42 * env + puff * (0.14 + 0.20 * vowel) * self.velocity);
        let hum_raw = glottal * (0.72 + 0.28 * vowel) + air;

        let form_1 = self.formant_1.process(hum_raw);
        let form_2 = self.formant_2.process(hum_raw);
        let form_3 = self.formant_3.process(hum_raw);
        // Preserve a little direct fundamental hum so low notes never thin out.
        let vocal_hum = hum_raw * 0.34 + form_1 * 0.56 + form_2 * (0.36 + 0.14 * vowel) + form_3 * (0.10 + 0.12 * vowel);

        // 2) Kazoo mirliton buzzing membrane (2x oversampled against aliasing).
        let drive = (buzz * (0.38 + 1.35 * pressure)).clamp(0.0, 1.85);
        let mem_in = vocal_hum * (1.35 + 1.55 * pressure);
        let mid_in = 0.5 * (self.membrane_prev_in + mem_in);
        self.membrane_prev_in = mem_in;

        let s0 = self.membrane_bp.process(mid_in);
        let b0 = mirliton_buzz(mid_in * 0.58 + s0 * 0.92, drive);
        let d0 = self.membrane_decim_lp.process(b0);

        let s1 = self.membrane_bp.process(mem_in);
        let b1 = mirliton_buzz(mem_in * 0.58 + s1 * 0.92, drive);
        let d1 = self.membrane_decim_lp.process(b1);

        let membrane_out = 0.5 * (d0 + d1);
        let membrane_energy = (membrane_out.abs() * (0.95 + 0.75 * buzz)).clamp(0.0, 1.0);

        // Quiet breath keeps more warm vocal hum; stronger breath shifts into lively buzz.
        let buzz_blend = (pressure * (0.48 + 0.52 * buzz)).clamp(0.0, 0.95);
        let excited = vocal_hum * (1.0 - 0.62 * buzz_blend) + membrane_out * (0.64 + 0.78 * buzz_blend);

        // 3) Hollow kazoo tube resonator: morph warm plastic <-> bright tin/brass.
        let m0 = self.tube_modes[0].process(excited);
        let m1 = self.tube_modes[1].process(excited);
        let m2 = self.tube_modes[2].process(excited);
        let m3 = self.tube_modes[3].process(excited);

        let tube_sum = m0 * (0.48 - 0.16 * body)
            + m1 * (0.50 + 0.18 * body)
            + m2 * (0.34 + 0.44 * body)
            + m3 * (0.10 + 0.46 * body);

        let voiced = sanitize((excited * 0.56 + tube_sum * 0.66) * pressure * 0.72);
        (voiced * self.pan_l, voiced * self.pan_r, membrane_energy, env)
    }
}

/// Short decorrelated stereo early-reflection network simulating close-mic wooden room air.
struct CloseAirAmbience {
    buf_l: Box<[f32]>,
    buf_r: Box<[f32]>,
    write: usize,
    damp_l: OnePoleLp,
    damp_r: OnePoleLp,
    sample_rate: f32,
}

impl CloseAirAmbience {
    fn new(sample_rate: f32) -> Self {
        Self {
            buf_l: vec![0.0; AIR_BUF_MAX_LEN].into_boxed_slice(),
            buf_r: vec![0.0; AIR_BUF_MAX_LEN].into_boxed_slice(),
            write: 0,
            damp_l: OnePoleLp::new(3_900.0, sample_rate),
            damp_r: OnePoleLp::new(3_550.0, sample_rate),
            sample_rate,
        }
    }

    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.damp_l.set_cutoff(3_900.0, sample_rate);
        self.damp_r.set_cutoff(3_550.0, sample_rate);
    }

    fn reset(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.write = 0;
        self.damp_l.reset();
        self.damp_r.reset();
    }

    #[inline(always)]
    fn read_tap(buf: &[f32], write: usize, delay_samples: usize) -> f32 {
        let len = buf.len();
        let d = delay_samples.clamp(1, len - 1);
        let idx = (write + len - d) % len;
        buf[idx]
    }

    #[inline]
    fn process(&mut self, in_l: f32, in_r: f32, amount: f32) -> (f32, f32) {
        let sr = self.sample_rate;
        let ms = |m: f32| ((m * 0.001 * sr) as usize).clamp(4, AIR_BUF_MAX_LEN - 2);

        let dl = self.damp_l.process(in_l);
        let dr = self.damp_r.process(in_r);

        // Write gently cross-fed mono-ish reflections.
        self.buf_l[self.write] = sanitize(dl + dr * 0.12);
        self.buf_r[self.write] = sanitize(dr + dl * 0.12);

        // Asymmetric short early reflections (~6–29 ms).
        let er_l = 0.42 * Self::read_tap(&self.buf_l, self.write, ms(6.7))
            + 0.28 * Self::read_tap(&self.buf_r, self.write, ms(13.1))
            + 0.18 * Self::read_tap(&self.buf_l, self.write, ms(21.4))
            + 0.12 * Self::read_tap(&self.buf_r, self.write, ms(28.9));
        let er_r = 0.42 * Self::read_tap(&self.buf_r, self.write, ms(7.9))
            + 0.28 * Self::read_tap(&self.buf_l, self.write, ms(14.8))
            + 0.18 * Self::read_tap(&self.buf_r, self.write, ms(23.7))
            + 0.12 * Self::read_tap(&self.buf_l, self.write, ms(30.3));

        self.write += 1;
        if self.write >= AIR_BUF_MAX_LEN {
            self.write = 0;
        }

        let wet = amount * 0.36;
        (in_l + er_l * wet, in_r + er_r * wet)
    }
}

/// Complete 8-voice kazoo instrument with close-mic EQ, preamp saturation, and micro-ambience.
pub struct KazooSection {
    sample_rate: f32,
    voices: Vec<KazooVoice>,
    held_stack: [u8; HELD_STACK_CAP],
    held_len: usize,
    voice_age_counter: u64,
    // Shared performance controllers.
    pitch_bend: Smoother,
    mod_wheel: Smoother,
    breath_cc: Smoother,
    aftertouch: Smoother,
    // Close-mic & vintage preamp chain.
    prox_l: Biquad,
    prox_r: Biquad,
    presence_l: Biquad,
    presence_r: Biquad,
    air_room: CloseAirAmbience,
    mic_warmth_s: Smoother,
    preamp_s: Smoother,
    air_s: Smoother,
    last_warmth_db: f32,
    last_presence_db: f32,
    eq_update_counter: u8,
}

impl KazooSection {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.clamp(8_000.0, 192_000.0);
        let voices = (0..MAX_VOICES).map(|i| KazooVoice::new(i, sr)).collect();
        let mut s = Self {
            sample_rate: sr,
            voices,
            held_stack: [0; HELD_STACK_CAP],
            held_len: 0,
            voice_age_counter: 0,
            pitch_bend: Smoother::new(0.0, 6.0, sr),
            mod_wheel: Smoother::new(0.0, 12.0, sr),
            breath_cc: Smoother::new(1.0, 12.0, sr),
            aftertouch: Smoother::new(0.0, 14.0, sr),
            prox_l: Biquad::default(),
            prox_r: Biquad::default(),
            presence_l: Biquad::default(),
            presence_r: Biquad::default(),
            air_room: CloseAirAmbience::new(sr),
            mic_warmth_s: Smoother::new(0.52, 15.0, sr),
            preamp_s: Smoother::new(0.28, 15.0, sr),
            air_s: Smoother::new(0.18, 20.0, sr),
            last_warmth_db: -100.0,
            last_presence_db: -100.0,
            eq_update_counter: 0,
        };
        s.update_mic_eq(0.52, 0.68);
        s
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sample_rate.clamp(8_000.0, 192_000.0);
        self.sample_rate = sr;
        for v in &mut self.voices {
            v.set_sample_rate(sr);
        }
        self.pitch_bend.set_time_ms(6.0, sr);
        self.mod_wheel.set_time_ms(12.0, sr);
        self.breath_cc.set_time_ms(12.0, sr);
        self.aftertouch.set_time_ms(14.0, sr);
        self.mic_warmth_s.set_time_ms(15.0, sr);
        self.preamp_s.set_time_ms(15.0, sr);
        self.air_s.set_time_ms(20.0, sr);
        self.air_room.set_sample_rate(sr);
        self.last_warmth_db = -100.0;
        self.update_mic_eq(self.mic_warmth_s.current(), 0.68);
    }

    pub fn reset(&mut self) {
        for v in &mut self.voices {
            v.reset();
        }
        self.held_len = 0;
        self.pitch_bend.snap(0.0);
        self.mod_wheel.snap(0.0);
        self.breath_cc.snap(1.0);
        self.aftertouch.snap(0.0);
        self.prox_l.reset();
        self.prox_r.reset();
        self.presence_l.reset();
        self.presence_r.reset();
        self.air_room.reset();
    }

    fn push_held(&mut self, note: u8) {
        self.remove_held(note);
        if self.held_len < HELD_STACK_CAP {
            self.held_stack[self.held_len] = note;
            self.held_len += 1;
        } else {
            self.held_stack.rotate_left(1);
            self.held_stack[HELD_STACK_CAP - 1] = note;
        }
    }

    fn remove_held(&mut self, note: u8) {
        let mut i = 0;
        while i < self.held_len {
            if self.held_stack[i] == note {
                for j in i..self.held_len - 1 {
                    self.held_stack[j] = self.held_stack[j + 1];
                }
                self.held_len -= 1;
            } else {
                i += 1;
            }
        }
    }

    pub fn note_on(&mut self, note: u8, velocity: f32, mode: VoiceMode) {
        let note = note.min(127);
        self.voice_age_counter = self.voice_age_counter.wrapping_add(1);
        let age = self.voice_age_counter;
        self.push_held(note);

        if mode == VoiceMode::MonoLegato {
            // Silence any extra poly voices smoothly if switching modes mid-note.
            for v in &mut self.voices[1..] {
                v.held = false;
                v.env.note_off();
            }
            let legato = self.voices[0].active && !self.voices[0].env.is_idle();
            self.voices[0].trigger(note, velocity, age, legato);
            return;
        }

        // Poly allocation priority: same note -> idle voice -> oldest releasing -> oldest active.
        if let Some(idx) = self.voices.iter().position(|v| v.active && v.note == note) {
            self.voices[idx].trigger(note, velocity, age, false);
            return;
        }
        if let Some(idx) = self.voices.iter().position(|v| !v.active) {
            self.voices[idx].trigger(note, velocity, age, false);
            return;
        }
        let steal_idx = self
            .voices
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| (v.held as u8, v.age))
            .map(|(i, _)| i)
            .unwrap_or(0);
        self.voices[steal_idx].trigger(note, velocity, age, false);
    }

    pub fn note_off(&mut self, note: u8, mode: VoiceMode) {
        let note = note.min(127);
        self.remove_held(note);

        if mode == VoiceMode::MonoLegato {
            if self.held_len > 0 {
                // Return to the most recently held note with smooth legato glide.
                let prev = self.held_stack[self.held_len - 1];
                if self.voices[0].note != prev {
                    self.voices[0].note = prev;
                    self.voices[0].target_note = prev as f32;
                }
            } else {
                self.voices[0].held = false;
                self.voices[0].env.note_off();
            }
            return;
        }

        for v in &mut self.voices {
            if v.active && v.note == note && v.held {
                v.held = false;
                v.env.note_off();
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        self.held_len = 0;
        for v in &mut self.voices {
            v.held = false;
            v.env.note_off();
        }
    }

    /// Gently releases secondary voices `[1..]` when switching to mono-legato mode.
    pub fn release_extra_voices(&mut self) {
        for v in &mut self.voices[1..] {
            v.held = false;
            v.env.note_off();
        }
    }

    pub fn set_pitch_bend(&mut self, value: f32) {
        self.pitch_bend.snap(value.clamp(-1.0, 1.0));
    }

    pub fn set_mod_wheel(&mut self, value: f32) {
        self.mod_wheel.snap(value.clamp(0.0, 1.0));
    }

    pub fn set_breath(&mut self, value: f32) {
        self.breath_cc.snap(value.clamp(0.0, 1.0));
    }

    pub fn set_aftertouch(&mut self, value: f32) {
        self.aftertouch.snap(value.clamp(0.0, 1.0));
    }

    fn update_mic_eq(&mut self, warmth: f32, body: f32) {
        // Proximity warmth around 200 Hz (ribbon close-mic effect).
        let warmth_db = warmth * 6.0 - 0.5;
        let presence_db = 0.8 + body * 2.4 - warmth * 1.1;
        if (warmth_db - self.last_warmth_db).abs() > 0.04 {
            self.prox_l
                .set_low_shelf(205.0, 0.72, warmth_db, self.sample_rate);
            self.prox_r
                .set_low_shelf(205.0, 0.72, warmth_db, self.sample_rate);
            self.last_warmth_db = warmth_db;
        }
        if (presence_db - self.last_presence_db).abs() > 0.04 {
            self.presence_l
                .set_high_shelf(3_350.0, 0.75, presence_db, self.sample_rate);
            self.presence_r
                .set_high_shelf(3_350.0, 0.75, presence_db, self.sample_rate);
            self.last_presence_db = presence_db;
        }
    }

    #[inline]
    pub fn process(&mut self, params: &ParamSnapshot) -> KazooFrame {
        use crate::params::ParamId;
        let sr = self.sample_rate;
        let buzz = params.get(ParamId::KazooBuzz);
        let body = params.get(ParamId::KazooBody);
        let breath = params.get(ParamId::KazooBreath);
        let vowel = params.get(ParamId::KazooVowel);
        let vibrato = params.get(ParamId::KazooVibrato);
        let attack_ms = params.get(ParamId::KazooAttack).max(2.0);
        let release_ms = params.get(ParamId::KazooRelease).max(15.0);
        let glide_ms = params.get(ParamId::KazooGlide);
        let warmth = self.mic_warmth_s.next(params.get(ParamId::KazooMicWarmth));
        let preamp = self.preamp_s.next(params.get(ParamId::KazooPreampDrive));
        let air = self.air_s.next(params.get(ParamId::KazooAirRoom));

        let attack_coeff = 1.0 - (-1.0 / (attack_ms * 0.001 * sr)).exp();
        let release_coeff = 1.0 - (-1.0 / (release_ms * 0.001 * sr)).exp();
        let puff_decay = (-1.0 / (0.022 * sr)).exp();
        let glide_coeff = if glide_ms <= 0.5 {
            1.0
        } else {
            1.0 - (-1.0 / (glide_ms * 0.001 * sr)).exp()
        };

        let pb_semi = self.pitch_bend.current() * 2.0;
        let mw = self.mod_wheel.current();
        let bcc = self.breath_cc.current();
        let at = self.aftertouch.current();

        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        let mut max_membrane = 0.0_f32;
        let mut max_env = 0.0_f32;
        let mut key_sum = 0.0_f32;
        let mut key_weight = 0.0_f32;
        let mut active_voices: u8 = 0;
        let mut active_notes = [0_u64; 2];

        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            let (vl, vr, mem, env) = v.process(
                sr,
                buzz,
                body,
                breath,
                vowel,
                vibrato,
                attack_coeff,
                release_coeff,
                puff_decay,
                glide_coeff,
                pb_semi,
                mw,
                bcc,
                at,
            );
            if v.active {
                sum_l += vl;
                sum_r += vr;
                max_membrane = max_membrane.max(mem);
                max_env = max_env.max(env);
                key_sum += v.current_note * env;
                key_weight += env;
                active_voices += 1;
                if v.held {
                    let word = (v.note >> 6) as usize;
                    if word < 2 {
                        active_notes[word] |= 1_u64 << (v.note & 63);
                    }
                }
            }
        }

        // Gentle polyphony headroom scaling keeps chords clean without flattening solos.
        let poly_scale = 0.62;
        sum_l *= poly_scale;
        sum_r *= poly_scale;

        if self.eq_update_counter == 0 {
            self.update_mic_eq(warmth, body);
        }
        self.eq_update_counter = (self.eq_update_counter + 1) & 15;

        // Close-mic proximity warmth & presence shelf.
        let mut l = self.presence_l.process(self.prox_l.process(sum_l));
        let mut r = self.presence_r.process(self.prox_r.process(sum_r));

        // Subtle vintage tube/optical preamp saturation.
        if preamp > 0.001 {
            l = asymmetric_tube(l, preamp);
            r = asymmetric_tube(r, preamp);
        }

        // Subtle intimate early-reflection room air.
        if air > 0.001 {
            let (al, ar) = self.air_room.process(l, r, air);
            l = al;
            r = ar;
        }

        let keytrack_note = if key_weight > 1.0e-4 {
            key_sum / key_weight
        } else {
            60.0
        };

        KazooFrame {
            left: sanitize(l),
            right: sanitize(r),
            membrane_energy: max_membrane,
            breath_env: max_env,
            keytrack_note,
            active_voices,
            active_notes,
        }
    }
}
