//! Warm & slightly fuzzy 2x oversampled Zero-Delay Feedback (ZDF) 4-pole analog ladder LPF.

use std::f32::consts::PI;

use crate::dsp_math::{fast_tanh, sanitize, soft_fuzz, OnePoleLp, Smoother};
use crate::params::{ParamId, ParamSnapshot};

#[derive(Clone, Copy, Debug, Default)]
struct LadderChannel {
    s1: f32,
    s2: f32,
    s3: f32,
    s4: f32,
    prev_in: f32,
    decim_lp: OnePoleLp,
}

impl LadderChannel {
    fn new(sample_rate: f32) -> Self {
        Self {
            s1: 0.0,
            s2: 0.0,
            s3: 0.0,
            s4: 0.0,
            prev_in: 0.0,
            decim_lp: OnePoleLp::new((sample_rate * 0.42).min(19_000.0), sample_rate * 2.0),
        }
    }

    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.decim_lp
            .set_cutoff((sample_rate * 0.42).min(19_000.0), sample_rate * 2.0);
    }

    fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
        self.s3 = 0.0;
        self.s4 = 0.0;
        self.prev_in = 0.0;
        self.decim_lp.reset();
    }

    /// Runs a single oversampled ZDF 4-pole ladder step with nonlinear feedback.
    #[inline(always)]
    fn tick(&mut self, x: f32, g: f32, k: f32, fuzz: f32) -> (f32, f32) {
        let driven = soft_fuzz(x, fuzz);
        // Subtle bass compensation so high resonance retains warm body.
        let comp = driven * (1.0 + k * 0.24);
        let sat_delta = (driven - x).abs();

        let big_g = g / (1.0 + g);
        let g2 = big_g * big_g;
        let g3 = g2 * big_g;
        let g4 = g2 * g2;

        let s_sum = g3 * self.s1 + g2 * self.s2 + big_g * self.s3 + self.s4;
        let fb_sat = fast_tanh(s_sum * 0.92) * 1.08;
        let u = (comp - k * fb_sat) / (1.0 + k * g4);

        // 4 cascaded TPT 1-pole integrators with gentle saturation between stages.
        let v1 = (u - self.s1) * big_g;
        let y1 = fast_tanh((v1 + self.s1) * 0.85) * 1.17;
        self.s1 = sanitize(y1 + v1);

        let v2 = (y1 - self.s2) * big_g;
        let y2 = fast_tanh((v2 + self.s2) * 0.85) * 1.17;
        self.s2 = sanitize(y2 + v2);

        let v3 = (y2 - self.s3) * big_g;
        let y3 = fast_tanh((v3 + self.s3) * 0.85) * 1.17;
        self.s3 = sanitize(y3 + v3);

        let v4 = (y3 - self.s4) * big_g;
        let y4 = sanitize(v4 + self.s4);
        self.s4 = sanitize(y4 + v4);

        let fb_energy = (k * fb_sat.abs() * 0.25).clamp(0.0, 1.0);
        let glow = (sat_delta * 2.2 + fb_energy * 0.65).clamp(0.0, 1.0);
        (y4, glow)
    }

    #[inline]
    fn process_2x(&mut self, x: f32, g: f32, k: f32, fuzz: f32) -> (f32, f32) {
        let x = sanitize(x);
        let mid = 0.5 * (self.prev_in + x);
        self.prev_in = x;

        let (y0, glow0) = self.tick(mid, g, k, fuzz);
        let d0 = self.decim_lp.process(y0);

        let (y1, glow1) = self.tick(x, g, k, fuzz);
        let d1 = self.decim_lp.process(y1);

        (sanitize(0.5 * (d0 + d1)), glow0.max(glow1))
    }
}

/// Stereo ZDF 4-pole fuzzy low-pass filter stage.
pub struct FuzzyLadderFilter {
    sample_rate: f32,
    left: LadderChannel,
    right: LadderChannel,
    cutoff_s: Smoother,
    reso_s: Smoother,
    fuzz_s: Smoother,
}

impl FuzzyLadderFilter {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.clamp(8_000.0, 192_000.0);
        Self {
            sample_rate: sr,
            left: LadderChannel::new(sr),
            right: LadderChannel::new(sr),
            cutoff_s: Smoother::new(4_800.0, 10.0, sr),
            reso_s: Smoother::new(0.22, 12.0, sr),
            fuzz_s: Smoother::new(0.24, 14.0, sr),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sample_rate.clamp(8_000.0, 192_000.0);
        self.sample_rate = sr;
        self.left.set_sample_rate(sr);
        self.right.set_sample_rate(sr);
        self.cutoff_s.set_time_ms(10.0, sr);
        self.reso_s.set_time_ms(12.0, sr);
        self.fuzz_s.set_time_ms(14.0, sr);
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    /// Processes a stereo frame and returns `(left, right, fuzz_glow)`.
    #[inline]
    pub fn process(
        &mut self,
        in_l: f32,
        in_r: f32,
        breath_env: f32,
        keytrack_note: f32,
        params: &ParamSnapshot,
    ) -> (f32, f32, f32) {
        let base_cutoff = self.cutoff_s.next(params.get(ParamId::FilterCutoff));
        let reso = self.reso_s.next(params.get(ParamId::FilterResonance));
        let fuzz = self.fuzz_s.next(params.get(ParamId::FilterFuzz));
        let env_amt = params.get(ParamId::FilterEnvAmount);
        let keytrack = params.get(ParamId::FilterKeytrack);

        // Exponential pitch-space modulation: up to ±3.5 octaves from breath, keytracked around C4.
        let key_oct = ((keytrack_note - 60.0) / 12.0) * keytrack;
        let env_oct = env_amt * breath_env * 3.5;
        let os_sr = self.sample_rate * 2.0;
        let max_fc = (self.sample_rate * 0.44).min(18_500.0);

        let fc_base = (base_cutoff * (2.0_f32).powf(key_oct + env_oct)).clamp(60.0, max_fc);
        // Tiny component-tolerance stereo offset for analog warmth.
        let fc_l = (fc_base * 0.992).clamp(60.0, max_fc);
        let fc_r = (fc_base * 1.008).clamp(60.0, max_fc);

        let g_l = (PI * fc_l / os_sr).tan().clamp(1.0e-4, 0.92);
        let g_r = (PI * fc_r / os_sr).tan().clamp(1.0e-4, 0.92);

        // Musical resonance up to warm self-oscillation edge at 100%.
        let k = (reso.clamp(0.0, 1.0).powf(0.85)) * 3.85;

        let (out_l, glow_l) = self.left.process_2x(in_l, g_l, k, fuzz);
        let (out_r, glow_r) = self.right.process_2x(in_r, g_r, k, fuzz);

        (out_l, out_r, glow_l.max(glow_r))
    }
}
