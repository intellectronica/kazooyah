//! Pure-Rust, real-time-safe DSP engine for **Kazooyah**.
//!
//! Signal chain:
//! 1. Expressive 8-voice kazoo (vocal hum exciter, 2× oversampled mirliton buzzing
//!    membrane, hollow tube modal resonator, close-mic warmth, vintage preamp, and
//!    subtle early-reflection air ambience).
//! 2. Warm, slightly fuzzy 2× oversampled ZDF 4-pole analogue ladder low-pass filter.
//! 3. Stereo / multi-head analogue tape delay with Hermite interpolation,
//!    inertia-damped pitch swoops, dual-rate wow & flutter, oxide saturation,
//!    optional tape hiss, and musical feedback soft-limiting up to 110%.
//! 4. DC blocker, master output gain, and transparent safety soft limiter.

pub mod dsp_math;
pub mod events;
pub mod filter;
pub mod kazoo;
pub mod meters;
pub mod params;
pub mod presets;
pub mod tape_delay;

use std::sync::Arc;

use dsp_math::{db_to_lin, sanitize, soft_limit, DcBlocker, Smoother};
pub use events::{NoteEvent, UiEventQueue};
use filter::FuzzyLadderFilter;
pub use kazoo::MAX_VOICES;
use kazoo::KazooSection;
pub use meters::{MeterSnapshot, MeterState};
pub use params::{
    HeadMode, ParamCurve, ParamDescriptor, ParamGroup, ParamId, ParamSnapshot, ParamState,
    SyncDivision, VoiceMode, PARAMS,
};
pub use presets::{Preset, PRESETS};
use tape_delay::AnalogTapeDelay;

/// Single stereo sample pair.
#[derive(Clone, Copy, Debug, Default)]
pub struct StereoFrame {
    pub left: f32,
    pub right: f32,
}

/// Complete Kazooyah stereo synthesiser engine.
///
/// Once constructed (or reconfigured via [`Self::set_sample_rate`]), [`Self::process_stereo`]
/// performs zero heap allocations, locks, or I/O.
pub struct KazooyahEngine {
    sample_rate: f32,
    tempo_bpm: f32,
    params: Arc<ParamState>,
    meters: Arc<MeterState>,
    ui_events: Arc<UiEventQueue>,
    kazoo: KazooSection,
    filter: FuzzyLadderFilter,
    delay: AnalogTapeDelay,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    out_gain_s: Smoother,
    // Persistent smoothed UI meter envelopes.
    meter_peak_l: f32,
    meter_peak_r: f32,
    meter_rms_l: f32,
    meter_rms_r: f32,
    meter_membrane: f32,
    meter_fuzz: f32,
    meter_vu: f32,
    meter_fb_energy: f32,
    last_mode: VoiceMode,
}

impl KazooyahEngine {
    /// Creates a new engine with freshly allocated lock-free parameter, meter, and event handles.
    pub fn new(sample_rate: f32) -> Self {
        Self::new_with_shared(
            sample_rate,
            Arc::new(ParamState::new()),
            Arc::new(MeterState::new()),
            Arc::new(UiEventQueue::new()),
        )
    }

    /// Creates a new engine wired to caller-owned lock-free handles (ideal for VST3/AU/standalone).
    pub fn new_with_shared(
        sample_rate: f32,
        params: Arc<ParamState>,
        meters: Arc<MeterState>,
        ui_events: Arc<UiEventQueue>,
    ) -> Self {
        let sr = sample_rate.clamp(8_000.0, 192_000.0);
        let init_gain = db_to_lin(params.get(ParamId::OutputGainDb));
        let mut engine = Self {
            sample_rate: sr,
            tempo_bpm: 120.0,
            params,
            meters,
            ui_events,
            kazoo: KazooSection::new(sr),
            filter: FuzzyLadderFilter::new(sr),
            delay: AnalogTapeDelay::new(sr),
            dc_l: DcBlocker::new(18.0, sr),
            dc_r: DcBlocker::new(18.0, sr),
            out_gain_s: Smoother::new(init_gain, 12.0, sr),
            meter_peak_l: 0.0,
            meter_peak_r: 0.0,
            meter_rms_l: 0.0,
            meter_rms_r: 0.0,
            meter_membrane: 0.0,
            meter_fuzz: 0.0,
            meter_vu: 0.0,
            meter_fb_energy: 0.0,
            last_mode: VoiceMode::Poly,
        };
        engine.delay.snap_delay_ms(engine.params.get(ParamId::DelayTimeMs));
        engine
    }

    #[inline(always)]
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    #[inline(always)]
    pub fn params(&self) -> &Arc<ParamState> {
        &self.params
    }

    #[inline(always)]
    pub fn meters(&self) -> &Arc<MeterState> {
        &self.meters
    }

    #[inline(always)]
    pub fn ui_events(&self) -> &Arc<UiEventQueue> {
        &self.ui_events
    }

    #[inline(always)]
    pub fn set_param(&self, id: ParamId, plain: f32) {
        self.params.set(id, plain);
    }

    #[inline(always)]
    pub fn get_param(&self, id: ParamId) -> f32 {
        self.params.get(id)
    }

    #[inline(always)]
    pub fn meter_snapshot(&self) -> MeterSnapshot {
        self.meters.snapshot()
    }

    /// Updates host tempo (BPM) used when `delay.bpm_sync` is not `Free`.
    pub fn set_tempo(&mut self, bpm: f32) {
        if bpm.is_finite() {
            self.tempo_bpm = bpm.clamp(40.0, 260.0);
        }
    }

    /// Reconfigures DSP coefficients for a new sample rate without reallocating delay memory.
    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sample_rate.clamp(8_000.0, 192_000.0);
        self.sample_rate = sr;
        self.kazoo.set_sample_rate(sr);
        self.filter.set_sample_rate(sr);
        self.delay.set_sample_rate(sr);
        self.dc_l.set_sample_rate(18.0, sr);
        self.dc_r.set_sample_rate(18.0, sr);
        self.out_gain_s.set_time_ms(12.0, sr);
    }

    /// Silences voices and clears filter, ambience, and tape delay buffers.
    pub fn reset(&mut self) {
        self.kazoo.reset();
        self.filter.reset();
        self.delay.reset();
        self.dc_l.reset();
        self.dc_r.reset();
        self.ui_events.clear();
        self.meter_peak_l = 0.0;
        self.meter_peak_r = 0.0;
        self.meter_rms_l = 0.0;
        self.meter_rms_r = 0.0;
        self.meter_membrane = 0.0;
        self.meter_fuzz = 0.0;
        self.meter_vu = 0.0;
        self.meter_fb_energy = 0.0;
        self.meters.reset();
    }

    /// Applies one of the curated presets by index and snaps delay inertia to avoid unwanted swoop.
    pub fn apply_preset(&mut self, index: usize) -> Option<&'static Preset> {
        let preset = PRESETS.get(index)?;
        self.params.apply_preset(preset);
        self.delay.snap_delay_ms(self.params.get(ParamId::DelayTimeMs));
        self.last_mode = VoiceMode::from_plain(self.params.get(ParamId::KazooVoiceMode));
        Some(preset)
    }

    /// Triggers a MIDI note-on directly on the audio thread.
    pub fn note_on(&mut self, note: u8, velocity: f32) {
        let mode = VoiceMode::from_plain(self.params.get(ParamId::KazooVoiceMode));
        if velocity <= 0.0 {
            self.kazoo.note_off(note, mode);
        } else {
            self.kazoo.note_on(note, velocity.clamp(0.0, 1.0), mode);
        }
    }

    /// Releases a MIDI note directly on the audio thread.
    pub fn note_off(&mut self, note: u8) {
        let mode = VoiceMode::from_plain(self.params.get(ParamId::KazooVoiceMode));
        self.kazoo.note_off(note, mode);
    }

    /// Releases all active notes (allowing release envelopes and tape echoes to decay).
    pub fn all_notes_off(&mut self) {
        self.kazoo.all_notes_off();
    }

    /// Sets normalised pitch bend in `[-1.0, 1.0]` (±2 semitones).
    pub fn pitch_bend(&mut self, value: f32) {
        self.kazoo.set_pitch_bend(value);
    }

    /// Sets modulation wheel (CC1) in `[0.0, 1.0]`.
    pub fn mod_wheel(&mut self, value: f32) {
        self.kazoo.set_mod_wheel(value);
    }

    /// Sets breath / expression controller (CC2 / CC11) in `[0.0, 1.0]`.
    pub fn breath_cc(&mut self, value: f32) {
        self.kazoo.set_breath(value);
    }

    /// Sets channel aftertouch in `[0.0, 1.0]`.
    pub fn aftertouch(&mut self, value: f32) {
        self.kazoo.set_aftertouch(value);
    }

    /// Dispatches a [`NoteEvent`] directly on the audio thread.
    pub fn handle_event(&mut self, event: NoteEvent) {
        match event {
            NoteEvent::NoteOn { note, velocity } => self.note_on(note, velocity),
            NoteEvent::NoteOff { note } => self.note_off(note),
            NoteEvent::AllNotesOff => self.all_notes_off(),
            NoteEvent::PitchBend { value } => self.pitch_bend(value),
            NoteEvent::ModWheel { value } => self.mod_wheel(value),
            NoteEvent::Breath { value } => self.breath_cc(value),
            NoteEvent::Aftertouch { value } => self.aftertouch(value),
        }
    }

    /// Drains any queued UI audition events. Called automatically by [`Self::process_stereo`].
    pub fn drain_ui_events(&mut self) {
        while let Some(ev) = self.ui_events.pop() {
            self.handle_event(ev);
        }
    }

    /// Processes a single stereo sample frame without updating atomic meters.
    #[inline]
    pub fn process_sample(&mut self, params: &ParamSnapshot) -> StereoFrame {
        let mode = params.voice_mode();
        if mode != self.last_mode {
            if mode == VoiceMode::MonoLegato {
                self.kazoo.release_extra_voices();
            }
            self.last_mode = mode;
        }

        let k = self.kazoo.process(params);
        let (fl, fr, _glow) =
            self.filter
                .process(k.left, k.right, k.breath_env, k.keytrack_note, params);
        let d = self.delay.process(fl, fr, self.tempo_bpm, params);
        let gain = self.out_gain_s.next(db_to_lin(params.get(ParamId::OutputGainDb)));

        let out_l = soft_limit(self.dc_l.process(d.left) * gain, 0.88);
        let out_r = soft_limit(self.dc_r.process(d.right) * gain, 0.88);

        StereoFrame {
            left: sanitize(out_l),
            right: sanitize(out_r),
        }
    }

    /// Renders a block of stereo audio and publishes a fresh [`MeterSnapshot`] lock-free.
    pub fn process_stereo(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        self.drain_ui_events();

        let frames = out_l.len().min(out_r.len());
        if frames == 0 {
            return;
        }

        let params = self.params.snapshot();
        let mode = params.voice_mode();
        if mode != self.last_mode {
            if mode == VoiceMode::MonoLegato {
                self.kazoo.release_extra_voices();
            }
            self.last_mode = mode;
        }

        let target_gain = db_to_lin(params.get(ParamId::OutputGainDb));

        let mut blk_peak_l = 0.0_f32;
        let mut blk_peak_r = 0.0_f32;
        let mut blk_sq_l = 0.0_f32;
        let mut blk_sq_r = 0.0_f32;
        let mut blk_membrane = 0.0_f32;
        let mut blk_fuzz = 0.0_f32;
        let mut blk_vu = 0.0_f32;
        let mut blk_fb = 0.0_f32;
        let mut last_speed = 1.0_f32;
        let mut last_wobble = 0.0_f32;
        let mut last_voices = 0_u8;
        let mut last_notes = [0_u64; 2];

        for i in 0..frames {
            let k = self.kazoo.process(&params);
            let (fl, fr, glow) =
                self.filter
                    .process(k.left, k.right, k.breath_env, k.keytrack_note, &params);
            let d = self.delay.process(fl, fr, self.tempo_bpm, &params);
            let gain = self.out_gain_s.next(target_gain);

            let l = sanitize(soft_limit(self.dc_l.process(d.left) * gain, 0.88));
            let r = sanitize(soft_limit(self.dc_r.process(d.right) * gain, 0.88));

            out_l[i] = l;
            out_r[i] = r;

            let al = l.abs();
            let ar = r.abs();
            blk_peak_l = blk_peak_l.max(al);
            blk_peak_r = blk_peak_r.max(ar);
            blk_sq_l += l * l;
            blk_sq_r += r * r;
            blk_membrane = blk_membrane.max(k.membrane_energy);
            blk_fuzz = blk_fuzz.max(glow);
            blk_vu = blk_vu.max(d.vu_level);
            blk_fb = blk_fb.max(d.feedback_energy);
            last_speed = d.effective_speed;
            last_wobble = d.wobble;
            last_voices = k.active_voices;
            last_notes = k.active_notes;
        }

        let inv_n = 1.0 / (frames as f32);
        let blk_rms_l = (blk_sq_l * inv_n).sqrt();
        let blk_rms_r = (blk_sq_r * inv_n).sqrt();

        // Smooth meter ballistics relative to block duration for consistent 60 fps visuals.
        let dt = (frames as f32) / self.sample_rate;
        let peak_rel = (-dt / 0.22).exp();
        let env_rel = (-dt / 0.14).exp();
        let vu_atk = 1.0 - (-dt / 0.045).exp();
        let vu_rel = (-dt / 0.28).exp();

        self.meter_peak_l = blk_peak_l.max(self.meter_peak_l * peak_rel);
        self.meter_peak_r = blk_peak_r.max(self.meter_peak_r * peak_rel);
        self.meter_rms_l = blk_rms_l.max(self.meter_rms_l * env_rel);
        self.meter_rms_r = blk_rms_r.max(self.meter_rms_r * env_rel);
        self.meter_membrane = blk_membrane.max(self.meter_membrane * env_rel);
        self.meter_fuzz = blk_fuzz.max(self.meter_fuzz * env_rel);
        self.meter_vu = if blk_vu > self.meter_vu {
            self.meter_vu + vu_atk * (blk_vu - self.meter_vu)
        } else {
            self.meter_vu * vu_rel
        };
        self.meter_fb_energy = blk_fb.max(self.meter_fb_energy * vu_rel);

        self.meters.store(&MeterSnapshot {
            peak_l: sanitize(self.meter_peak_l),
            peak_r: sanitize(self.meter_peak_r),
            rms_l: sanitize(self.meter_rms_l),
            rms_r: sanitize(self.meter_rms_r),
            kazoo_membrane: sanitize(self.meter_membrane),
            fuzz_glow: sanitize(self.meter_fuzz),
            tape_vu: sanitize(self.meter_vu),
            tape_feedback_energy: sanitize(self.meter_fb_energy),
            tape_speed: sanitize(last_speed),
            tape_wobble: sanitize(last_wobble),
            active_voices: last_voices,
            active_notes: last_notes,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_blocks(engine: &mut KazooyahEngine, total_frames: usize, block_size: usize) -> (Vec<f32>, Vec<f32>) {
        let mut out_l = Vec::with_capacity(total_frames);
        let mut out_r = Vec::with_capacity(total_frames);
        let mut bl = vec![0.0_f32; block_size];
        let mut br = vec![0.0_f32; block_size];
        let mut remaining = total_frames;
        while remaining > 0 {
            let n = remaining.min(block_size);
            engine.process_stereo(&mut bl[..n], &mut br[..n]);
            out_l.extend_from_slice(&bl[..n]);
            out_r.extend_from_slice(&br[..n]);
            remaining -= n;
        }
        (out_l, out_r)
    }

    fn rms(slice: &[f32]) -> f32 {
        if slice.is_empty() {
            return 0.0;
        }
        let sum: f32 = slice.iter().map(|x| x * x).sum();
        (sum / slice.len() as f32).sqrt()
    }

    fn peak(slice: &[f32]) -> f32 {
        slice.iter().fold(0.0_f32, |acc, &x| acc.max(x.abs()))
    }

    fn assert_finite(slice: &[f32], label: &str) {
        for (i, &s) in slice.iter().enumerate() {
            assert!(s.is_finite(), "{label}: non-finite sample {s} at index {i}");
        }
    }

    #[test]
    fn param_table_ordering_and_normalization_round_trip() {
        assert_eq!(PARAMS.len(), ParamId::COUNT);
        for (idx, desc) in PARAMS.iter().enumerate() {
            assert_eq!(desc.id.index(), idx, "Param descriptor index mismatch");
            assert_eq!(ParamId::from_string_id(desc.string_id), Some(desc.id));
            assert!(desc.min <= desc.default && desc.default <= desc.max);

            // Round-trip 11 sample points across [0, 1].
            for step in 0..=10 {
                let n = step as f32 * 0.1;
                let plain = desc.denormalize(n);
                assert!(plain >= desc.min - 1e-4 && plain <= desc.max + 1e-4);
                let n2 = desc.normalize(plain);
                if matches!(desc.curve, ParamCurve::Stepped) {
                    let p2 = desc.denormalize(n2);
                    assert!((p2 - plain).abs() < 1e-4, "{} stepped round-trip failed", desc.string_id);
                } else {
                    assert!(
                        (n2 - n).abs() < 1e-3,
                        "{}: norm {n} -> plain {plain} -> norm {n2}",
                        desc.string_id
                    );
                }
            }
            let formatted = desc.format_plain(desc.default);
            assert!(!formatted.is_empty(), "{} formatter returned empty", desc.string_id);
        }
    }

    #[test]
    fn non_silent_note_output_and_active_meters() {
        let mut engine = KazooyahEngine::new(48_000.0);
        engine.note_on(64, 0.85);
        let (l, r) = render_blocks(&mut engine, 24_000, 256);
        assert_finite(&l, "left");
        assert_finite(&r, "right");
        assert!(rms(&l) > 0.02, "expected audible left signal, got rms {}", rms(&l));
        assert!(rms(&r) > 0.02, "expected audible right signal, got rms {}", rms(&r));

        let m = engine.meter_snapshot();
        assert_eq!(m.active_voices, 1);
        assert!(m.is_note_active(64));
        assert!(!m.is_note_active(60));
        assert!(m.kazoo_membrane > 0.05);
        assert!(m.peak_l > 0.05);
    }

    #[test]
    fn silence_after_release_and_delay_tail_decay() {
        let mut engine = KazooyahEngine::new(48_000.0);
        engine.set_param(ParamId::DelayHiss, 0.0);
        engine.set_param(ParamId::DelayFeedback, 0.35);
        engine.set_param(ParamId::DelayTimeMs, 180.0);
        engine.set_param(ParamId::KazooRelease, 80.0);
        engine.note_on(60, 0.8);
        let _ = render_blocks(&mut engine, 12_000, 256);

        engine.note_off(60);
        // Wait 4 seconds for release + echo repeats to die down below -60 dB.
        let _ = render_blocks(&mut engine, 48_000 * 4, 512);
        let (tail_l, tail_r) = render_blocks(&mut engine, 8_192, 512);
        assert_finite(&tail_l, "tail_l");
        assert_finite(&tail_r, "tail_r");
        assert!(peak(&tail_l) < 0.002, "tail_l did not decay: peak {}", peak(&tail_l));
        assert!(peak(&tail_r) < 0.002, "tail_r did not decay: peak {}", peak(&tail_r));
        assert_eq!(engine.meter_snapshot().active_voices, 0);
    }

    #[test]
    fn extreme_parameter_sweep_never_produces_nan_or_inf() {
        let mut engine = KazooyahEngine::new(48_000.0);
        engine.set_param(ParamId::FilterCutoff, 200.0);
        engine.set_param(ParamId::FilterResonance, 1.0);
        engine.set_param(ParamId::FilterFuzz, 1.0);
        engine.set_param(ParamId::FilterEnvAmount, 1.0);
        engine.set_param(ParamId::KazooBuzz, 1.0);
        engine.set_param(ParamId::KazooPreampDrive, 1.0);
        engine.set_param(ParamId::DelayEnabled, 1.0);
        engine.set_param(ParamId::DelayFeedback, 1.10);
        engine.set_param(ParamId::DelayMix, 1.0);
        engine.set_param(ParamId::DelayWowFlutter, 1.0);
        engine.set_param(ParamId::DelayTapeAge, 1.0);
        engine.set_param(ParamId::DelayHiss, 1.0);
        engine.set_param(ParamId::OutputGainDb, 12.0);

        for n in [48, 52, 55, 60, 64, 67, 72, 76] {
            engine.note_on(n, 1.0);
        }

        // Rapidly jump delay time and head mode and filter cutoff across ~3 seconds.
        let mut l = vec![0.0_f32; 256];
        let mut r = vec![0.0_f32; 256];
        for step in 0..550 {
            let delay_ms = if step % 2 == 0 { 30.0 } else { 1_200.0 };
            engine.set_param(ParamId::DelayTimeMs, delay_ms);
            engine.set_param(ParamId::DelayHeadMode, (step % 5) as f32);
            engine.set_param(ParamId::FilterCutoff, if step % 3 == 0 { 200.0 } else { 18_000.0 });
            engine.process_stereo(&mut l, &mut r);
            assert_finite(&l, "extreme_l");
            assert_finite(&r, "extreme_r");
            assert!(peak(&l) <= 1.05, "safety limiter exceeded on L: {}", peak(&l));
            assert!(peak(&r) <= 1.05, "safety limiter exceeded on R: {}", peak(&r));
        }

        let m = engine.meter_snapshot();
        assert!(m.tape_vu.is_finite() && m.tape_speed.is_finite() && m.fuzz_glow.is_finite());
    }

    #[test]
    fn multi_sample_rates_render_cleanly() {
        for sr in [44_100.0_f32, 48_000.0, 96_000.0] {
            let mut engine = KazooyahEngine::new(sr);
            engine.note_on(62, 0.8);
            let (l, r) = render_blocks(&mut engine, (sr * 0.4) as usize, 256);
            assert_finite(&l, "multi_sr_l");
            assert_finite(&r, "multi_sr_r");
            assert!(rms(&l) > 0.015, "silent at {sr} Hz");
            assert!(rms(&r) > 0.015, "silent at {sr} Hz");

            // Also verify dynamic set_sample_rate works without NaN.
            engine.set_sample_rate(if sr < 50_000.0 { 96_000.0 } else { 44_100.0 });
            let (l2, r2) = render_blocks(&mut engine, 2_048, 256);
            assert_finite(&l2, "re_sr_l");
            assert_finite(&r2, "re_sr_r");
        }
    }

    #[test]
    fn presets_are_valid_and_distinct() {
        assert!(PRESETS.len() >= 8);
        let mut signatures: Vec<Vec<f32>> = Vec::new();

        for (idx, preset) in PRESETS.iter().enumerate() {
            assert!(!preset.name.is_empty());
            assert_eq!(preset.values.len(), ParamId::COUNT, "preset {} incomplete", preset.name);

            let mut engine = KazooyahEngine::new(48_000.0);
            engine.apply_preset(idx).expect("preset should exist");
            engine.note_on(60, 0.82);
            let (l, r) = render_blocks(&mut engine, 16_000, 256);
            assert_finite(&l, preset.name);
            assert_finite(&r, preset.name);
            assert!(rms(&l) > 0.01, "preset {} produced silent audio", preset.name);

            // Check parameter vector uniqueness.
            let vec: Vec<f32> = ParamId::ALL.iter().map(|&id| engine.get_param(id)).collect();
            for (other_idx, other) in signatures.iter().enumerate() {
                let diff: f32 = vec
                    .iter()
                    .zip(other)
                    .zip(ParamId::ALL.iter())
                    .map(|((a, b), id)| (id.normalize(*a) - id.normalize(*b)).abs())
                    .sum();
                assert!(
                    diff > 0.6,
                    "preset {} too similar to preset {} (diff {diff})",
                    preset.name,
                    PRESETS[other_idx].name
                );
            }
            signatures.push(vec);
        }
    }

    #[test]
    fn mono_legato_glide_preserves_single_voice_and_slides_pitch() {
        let mut engine = KazooyahEngine::new(48_000.0);
        engine.set_param(ParamId::KazooVoiceMode, VoiceMode::MonoLegato.as_f32());
        engine.set_param(ParamId::KazooGlide, 160.0);
        engine.set_param(ParamId::DelayEnabled, 0.0);

        engine.note_on(57, 0.8);
        let _ = render_blocks(&mut engine, 4_000, 256);
        assert_eq!(engine.meter_snapshot().active_voices, 1);

        // Trigger overlapping octave jump while holding 57.
        engine.note_on(69, 0.85);
        let (mid_l, _) = render_blocks(&mut engine, 2_048, 256);
        assert_eq!(engine.meter_snapshot().active_voices, 1);
        assert_finite(&mid_l, "mono_glide");
        assert!(rms(&mid_l) > 0.02);

        // Releasing 69 while 57 is still held should keep the single voice sounding.
        engine.note_off(69);
        let _ = render_blocks(&mut engine, 2_048, 256);
        assert_eq!(engine.meter_snapshot().active_voices, 1);
    }

    #[test]
    fn polyphony_caps_at_max_voices_and_steals_cleanly() {
        let mut engine = KazooyahEngine::new(48_000.0);
        engine.set_param(ParamId::KazooVoiceMode, VoiceMode::Poly.as_f32());
        for note in 48..62 {
            engine.note_on(note, 0.7);
        }
        let (l, r) = render_blocks(&mut engine, 4_096, 256);
        assert_finite(&l, "steal_l");
        assert_finite(&r, "steal_r");
        assert_eq!(engine.meter_snapshot().active_voices as usize, MAX_VOICES);
        assert!(peak(&l) <= 1.05);
    }

    #[test]
    fn ui_event_queue_triggers_notes_lock_free() {
        let mut engine = KazooyahEngine::new(48_000.0);
        let q = Arc::clone(engine.ui_events());
        assert!(q.push(NoteEvent::NoteOn {
            note: 67,
            velocity: 0.9,
        }));
        let (l, r) = render_blocks(&mut engine, 8_192, 256);
        assert_finite(&l, "ui_q_l");
        assert_finite(&r, "ui_q_r");
        assert!(rms(&l) > 0.02);
        assert!(engine.meter_snapshot().is_note_active(67));
        assert!(q.push(NoteEvent::AllNotesOff));
        engine.drain_ui_events();
        assert!(q.is_empty());
    }
}
