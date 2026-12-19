//! Stereo multi-head analogue tape delay (Space Echo / Echoplex inspired).
//!
//! Features 4-point cubic Hermite interpolation, inertia-damped delay-time swoops,
//! dual-rate wow & flutter, five head modes, magnetic hysteresis saturation,
//! head-bump warmth, progressive high-cut, subtle optional tape hiss, and safe
//! feedback limiting for musical self-oscillation up to 110%.

use std::f32::consts::TAU;

use crate::dsp_math::{fast_tanh, hermite4, sanitize, soft_limit, Biquad, OnePoleLp, Smoother, XorShift32};
use crate::params::{HeadMode, ParamId, ParamSnapshot};

const MAX_SAMPLE_RATE: usize = 192_000;
const MAX_DELAY_SECS: f32 = 1.45;
const BUF_LEN: usize = ((MAX_SAMPLE_RATE as f32) * MAX_DELAY_SECS) as usize; // 278,400 samples/ch

/// Telemetry output from one tape-delay step.
#[derive(Clone, Copy, Debug, Default)]
pub struct TapeDelayFrame {
    pub left: f32,
    pub right: f32,
    pub vu_level: f32,
    pub feedback_energy: f32,
    pub effective_speed: f32,
    pub wobble: f32,
}

/// Asymmetric magnetic hysteresis-inspired soft saturation for worn tape oxide.
#[inline(always)]
fn tape_saturate(x: f32, age: f32) -> f32 {
    let x = sanitize(x);
    let drive = 1.0 + age * 2.2;
    let bias = age * 0.08;
    let sat = fast_tanh(x * drive + bias) - fast_tanh(bias);
    // Gentle soft compression compensates gain as age drives harder.
    sanitize(sat / (1.0 + age * 0.72))
}

/// Stereo multi-head analogue tape delay engine.
pub struct AnalogTapeDelay {
    sample_rate: f32,
    buf_l: Box<[f32]>,
    buf_r: Box<[f32]>,
    write: usize,
    // Inertia-damped physical tape delay follower (in ms).
    delay_ms_cur: f32,
    delay_ms_vel: f32,
    // Dual-rate wow & flutter oscillators.
    wow_phase: f32,
    flutter_phase_a: f32,
    flutter_phase_b: f32,
    drift_phase: f32,
    // Feedback loop voicing filters.
    head_bump_l: Biquad,
    head_bump_r: Biquad,
    high_cut_l: OnePoleLp,
    high_cut_r: OnePoleLp,
    low_cut_l: Biquad,
    low_cut_r: Biquad,
    fb_env_l: f32,
    fb_env_r: f32,
    // Smoothers.
    feedback_s: Smoother,
    mix_s: Smoother,
    wow_s: Smoother,
    age_s: Smoother,
    hiss_s: Smoother,
    enable_s: Smoother,
    last_age: f32,
    filter_update_counter: u8,
    rng: XorShift32,
    hiss_lp_l: OnePoleLp,
    hiss_lp_r: OnePoleLp,
    hiss_hp_l: Biquad,
    hiss_hp_r: Biquad,
}

impl AnalogTapeDelay {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.clamp(8_000.0, MAX_SAMPLE_RATE as f32);
        let mut s = Self {
            sample_rate: sr,
            buf_l: vec![0.0; BUF_LEN].into_boxed_slice(),
            buf_r: vec![0.0; BUF_LEN].into_boxed_slice(),
            write: 0,
            delay_ms_cur: 320.0,
            delay_ms_vel: 0.0,
            wow_phase: 0.0,
            flutter_phase_a: 0.19,
            flutter_phase_b: 0.61,
            drift_phase: 0.37,
            head_bump_l: Biquad::default(),
            head_bump_r: Biquad::default(),
            high_cut_l: OnePoleLp::new(5_500.0, sr),
            high_cut_r: OnePoleLp::new(5_200.0, sr),
            low_cut_l: Biquad::default(),
            low_cut_r: Biquad::default(),
            fb_env_l: 0.0,
            fb_env_r: 0.0,
            feedback_s: Smoother::new(0.44, 18.0, sr),
            mix_s: Smoother::new(0.28, 16.0, sr),
            wow_s: Smoother::new(0.26, 25.0, sr),
            age_s: Smoother::new(0.35, 25.0, sr),
            hiss_s: Smoother::new(0.12, 20.0, sr),
            enable_s: Smoother::new(1.0, 15.0, sr),
            last_age: -1.0,
            filter_update_counter: 0,
            rng: XorShift32::new(0xC0FF_EE42),
            hiss_lp_l: OnePoleLp::new(4_200.0, sr),
            hiss_lp_r: OnePoleLp::new(4_000.0, sr),
            hiss_hp_l: Biquad::default(),
            hiss_hp_r: Biquad::default(),
        };
        s.set_sample_rate(sr);
        s
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sample_rate.clamp(8_000.0, MAX_SAMPLE_RATE as f32);
        self.sample_rate = sr;
        self.feedback_s.set_time_ms(18.0, sr);
        self.mix_s.set_time_ms(16.0, sr);
        self.wow_s.set_time_ms(25.0, sr);
        self.age_s.set_time_ms(25.0, sr);
        self.hiss_s.set_time_ms(20.0, sr);
        self.enable_s.set_time_ms(15.0, sr);
        self.low_cut_l.set_highpass(115.0, 0.707, sr);
        self.low_cut_r.set_highpass(122.0, 0.707, sr);
        self.hiss_lp_l.set_cutoff(4_200.0, sr);
        self.hiss_lp_r.set_cutoff(3_950.0, sr);
        self.hiss_hp_l.set_highpass(380.0, 0.707, sr);
        self.hiss_hp_r.set_highpass(410.0, 0.707, sr);
        self.last_age = -1.0;
        self.update_tape_voicing(self.age_s.current());
    }

    pub fn reset(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.write = 0;
        self.delay_ms_vel = 0.0;
        self.fb_env_l = 0.0;
        self.fb_env_r = 0.0;
        self.head_bump_l.reset();
        self.head_bump_r.reset();
        self.high_cut_l.reset();
        self.high_cut_r.reset();
        self.low_cut_l.reset();
        self.low_cut_r.reset();
        self.hiss_lp_l.reset();
        self.hiss_lp_r.reset();
        self.hiss_hp_l.reset();
        self.hiss_hp_r.reset();
    }

    /// Snaps delay inertia straight to a target time (useful on preset load / tests).
    pub fn snap_delay_ms(&mut self, ms: f32) {
        self.delay_ms_cur = ms.clamp(30.0, 1_200.0);
        self.delay_ms_vel = 0.0;
    }

    fn update_tape_voicing(&mut self, age: f32) {
        if (age - self.last_age).abs() < 0.005 {
            return;
        }
        self.last_age = age;
        let sr = self.sample_rate;
        // Progressive high-cut: fresh tape ~10.5 kHz, worn aged tape ~2.3 kHz.
        let hc_l = (10_500.0 * (1.0 - age * 0.78)).clamp(1_900.0, sr * 0.44);
        let hc_r = (hc_l * 0.94).clamp(1_800.0, sr * 0.44);
        self.high_cut_l.set_cutoff(hc_l, sr);
        self.high_cut_r.set_cutoff(hc_r, sr);

        // Classic magnetic head-bump warmth around 100–120 Hz.
        let bump_db = 0.8 + age * 3.8;
        self.head_bump_l.set_peaking(105.0, 1.35, bump_db, sr);
        self.head_bump_r.set_peaking(112.0, 1.35, bump_db, sr);
    }

    #[inline(always)]
    fn read_hermite(buf: &[f32], write: usize, delay_samples: f32) -> f32 {
        let len = buf.len();
        let max_d = (len - 4) as f32;
        let d = delay_samples.clamp(2.0, max_d);
        let read_pos = (write as f32) - d + (len as f32);
        let idx1 = (read_pos.floor() as usize) % len;
        let frac = read_pos - read_pos.floor();
        let idx0 = if idx1 == 0 { len - 1 } else { idx1 - 1 };
        let idx2 = (idx1 + 1) % len;
        let idx3 = (idx1 + 2) % len;
        hermite4(buf[idx0], buf[idx1], buf[idx2], buf[idx3], frac)
    }

    #[inline]
    pub fn process(
        &mut self,
        in_l: f32,
        in_r: f32,
        tempo_bpm: f32,
        params: &ParamSnapshot,
    ) -> TapeDelayFrame {
        let sr = self.sample_rate;
        let enabled_target = if params.delay_enabled() { 1.0 } else { 0.0 };
        let enabled = self.enable_s.next(enabled_target);

        let sync = params.sync_division();
        let target_ms = if let Some(beats) = sync.beats() {
            let bpm = tempo_bpm.clamp(40.0, 260.0);
            ((60_000.0 / bpm) * beats).clamp(30.0, 1_200.0)
        } else {
            params.get(ParamId::DelayTimeMs).clamp(30.0, 1_200.0)
        };

        // 2nd-order inertia-damped spring follower for authentic tape transport pitch swoop.
        let dt = 1.0 / sr;
        let omega = 13.5; // Responsive yet weighty capstan inertia.
        let damping = 0.88;
        let accel = omega * omega * (target_ms - self.delay_ms_cur) - 2.0 * damping * omega * self.delay_ms_vel;
        self.delay_ms_vel += accel * dt;
        self.delay_ms_cur = (self.delay_ms_cur + self.delay_ms_vel * dt).clamp(24.0, 1_260.0);
        if !self.delay_ms_cur.is_finite() || !self.delay_ms_vel.is_finite() {
            self.delay_ms_cur = target_ms;
            self.delay_ms_vel = 0.0;
        }

        // Visual reel speed reflects capstan acceleration/deceleration.
        let speed_ratio = (target_ms / self.delay_ms_cur.max(20.0)).clamp(0.45, 2.2);

        // Dual-rate wow & flutter modulation.
        let wow_amt = self.wow_s.next(params.get(ParamId::DelayWowFlutter));
        self.drift_phase = (self.drift_phase + 0.17 * dt).fract();
        let drift = (self.drift_phase * TAU).sin();
        self.wow_phase = (self.wow_phase + (0.52 + 0.09 * drift) * dt).fract();
        self.flutter_phase_a = (self.flutter_phase_a + 6.1 * dt).fract();
        self.flutter_phase_b = (self.flutter_phase_b + 8.9 * dt).fract();

        let wow_l = (self.wow_phase * TAU).sin();
        let wow_r = ((self.wow_phase + 0.11) * TAU).sin();
        let flutter_l = 0.65 * (self.flutter_phase_a * TAU).sin()
            + 0.35 * (self.flutter_phase_b * TAU).sin();
        let flutter_r = 0.65 * ((self.flutter_phase_a + 0.23) * TAU).sin()
            + 0.35 * ((self.flutter_phase_b + 0.31) * TAU).sin();

        // Depth in ms: subtle gentle chorus shimmer at low settings, syrupy tape wobble at high.
        let mod_ms_l = wow_amt * (wow_l * 4.2 + flutter_l * 1.15);
        let mod_ms_r = wow_amt * (wow_r * 4.2 + flutter_r * 1.15);
        let wobble_vis = ((wow_l * 0.7 + flutter_l * 0.3) * (0.15 + 0.85 * wow_amt)).clamp(-1.0, 1.0);

        let base_samps = (self.delay_ms_cur * 0.001) * sr;
        let mod_samps_l = mod_ms_l * 0.001 * sr;
        let mod_samps_r = mod_ms_r * 0.001 * sr;
        let ms_to_samps = 0.001 * sr;

        let feedback = self.feedback_s.next(params.get(ParamId::DelayFeedback));
        let mix = self.mix_s.next(params.get(ParamId::DelayMix));
        let age = self.age_s.next(params.get(ParamId::DelayTapeAge));
        let hiss = self.hiss_s.next(params.get(ParamId::DelayHiss));
        let head_mode = params.head_mode();

        if self.filter_update_counter == 0 {
            self.update_tape_voicing(age);
        }
        self.filter_update_counter = (self.filter_update_counter + 1) & 15;

        // Read from the virtual magnetic tape heads.
        let (tap_l, tap_r, fb_src_l, fb_src_r) = match head_mode {
            HeadMode::SingleShort => {
                // Crisp tight single echo with slight stereo head-gap offset.
                let dl = (base_samps * 0.55 + mod_samps_l).max(4.0);
                let dr = (base_samps * 0.55 + 5.5 * ms_to_samps + mod_samps_r).max(4.0);
                let l = Self::read_hermite(&self.buf_l, self.write, dl);
                let r = Self::read_hermite(&self.buf_r, self.write, dr);
                (l, r, l, r)
            }
            HeadMode::SingleLong => {
                let dl = (base_samps + mod_samps_l).max(4.0);
                let dr = (base_samps + 9.0 * ms_to_samps + mod_samps_r).max(4.0);
                let l = Self::read_hermite(&self.buf_l, self.write, dl);
                let r = Self::read_hermite(&self.buf_r, self.write, dr);
                (l, r, l, r)
            }
            HeadMode::DualRhythmic => {
                // Dotted-eighth feel on Left (0.75x) + Quarter on Right (1.0x).
                let dl = (base_samps * 0.75 + mod_samps_l).max(4.0);
                let dr = (base_samps + mod_samps_r).max(4.0);
                let h_l = Self::read_hermite(&self.buf_l, self.write, dl);
                let h_r = Self::read_hermite(&self.buf_r, self.write, dr);
                let out_l = h_l * 0.85 + h_r * 0.25;
                let out_r = h_r * 0.85 + h_l * 0.25;
                (out_l, out_r, h_l, h_r)
            }
            HeadMode::MultiHeadLush => {
                // Space Echo 3-head staggered smear panned across L/C/R.
                let h1_l = Self::read_hermite(&self.buf_l, self.write, (base_samps * 0.43 + mod_samps_l).max(4.0));
                let h2_c = Self::read_hermite(&self.buf_r, self.write, (base_samps * 0.71 + mod_samps_r * 0.8).max(4.0));
                let h3_r = Self::read_hermite(&self.buf_r, self.write, (base_samps + mod_samps_r).max(4.0));
                let h3_l = Self::read_hermite(&self.buf_l, self.write, (base_samps * 0.98 + mod_samps_l * 1.1).max(4.0));
                let out_l = h1_l * 0.56 + h2_c * 0.36 + h3_l * 0.42;
                let out_r = h1_l * 0.22 + h2_c * 0.40 + h3_r * 0.58;
                (out_l, out_r, h2_c * 0.45 + h3_l * 0.55, h1_l * 0.30 + h3_r * 0.70)
            }
            HeadMode::StereoPingPong => {
                // True cross-fed bounce: first echo hits Left, then Right, etc.
                let dl = (base_samps + mod_samps_l).max(4.0);
                let dr = (base_samps + mod_samps_r).max(4.0);
                let l = Self::read_hermite(&self.buf_l, self.write, dl);
                let r = Self::read_hermite(&self.buf_r, self.write, dr);
                (l, r, r, l)
            }
        };

        // Tape hiss inside the feedback loop (warmly band-limited, very subtle).
        let hiss_amp = hiss * hiss * 0.0028 * (0.45 + 0.55 * age) * enabled;
        let hiss_l = if hiss_amp > 1.0e-7 {
            self.hiss_hp_l.process(self.hiss_lp_l.process(self.rng.next_bipolar())) * hiss_amp
        } else {
            0.0
        };
        let hiss_r = if hiss_amp > 1.0e-7 {
            self.hiss_hp_r.process(self.hiss_lp_r.process(self.rng.next_bipolar())) * hiss_amp
        } else {
            0.0
        };

        // Gentle feedback compression prevents runaway spikes while sustaining lush repeats.
        let env_atk = 1.0 - (-1.0 / (0.012 * sr)).exp();
        let env_rel = 1.0 - (-1.0 / (0.24 * sr)).exp();
        let abs_l = fb_src_l.abs();
        let abs_r = fb_src_r.abs();
        self.fb_env_l += (if abs_l > self.fb_env_l { env_atk } else { env_rel }) * (abs_l - self.fb_env_l);
        self.fb_env_r += (if abs_r > self.fb_env_r { env_atk } else { env_rel }) * (abs_r - self.fb_env_r);
        let comp_l = 1.0 / (1.0 + (self.fb_env_l - 0.55).max(0.0) * 1.15);
        let comp_r = 1.0 / (1.0 + (self.fb_env_r - 0.55).max(0.0) * 1.15);

        // Feedback loop voicing: head bump -> progressive high-cut -> gentle low-cut -> oxide sat.
        let mut fb_l = self.high_cut_l.process(self.head_bump_l.process(fb_src_l * comp_l));
        let mut fb_r = self.high_cut_r.process(self.head_bump_r.process(fb_src_r * comp_r));
        fb_l = self.low_cut_l.process(fb_l);
        fb_r = self.low_cut_r.process(fb_r);

        fb_l = tape_saturate(fb_l + hiss_l, age);
        fb_r = tape_saturate(fb_r + hiss_r, age);

        // Write input + feedback back onto the magnetic tape (soft-limited for 90%–110% bloom).
        let (write_in_l, write_in_r) = if head_mode == HeadMode::StereoPingPong {
            // Seed ping-pong cleanly into the left channel from summed stereo input.
            (0.65 * (in_l + in_r), 0.0)
        } else {
            (in_l, in_r)
        };

        let to_tape_l = soft_limit(write_in_l * enabled + fb_l * feedback, 0.72);
        let to_tape_r = soft_limit(write_in_r * enabled + fb_r * feedback, 0.72);

        self.buf_l[self.write] = sanitize(to_tape_l);
        self.buf_r[self.write] = sanitize(to_tape_r);
        self.write += 1;
        if self.write >= BUF_LEN {
            self.write = 0;
        }

        // Equal-power-flavoured dry/wet mix keeps dry punchy while wet swells musically.
        let wet_gain = mix.powf(0.85) * enabled;
        let dry_gain = 1.0 - (mix * 0.42 * enabled);
        let out_l = sanitize(in_l * dry_gain + tap_l * wet_gain);
        let out_r = sanitize(in_r * dry_gain + tap_r * wet_gain);

        let vu_level = (tap_l.abs().max(tap_r.abs()) * 1.45 * enabled).clamp(0.0, 1.5);
        let feedback_energy = ((fb_l.abs().max(fb_r.abs())) * feedback.clamp(0.0, 1.1) * enabled)
            .clamp(0.0, 1.0);

        TapeDelayFrame {
            left: out_l,
            right: out_r,
            vu_level,
            feedback_energy,
            effective_speed: speed_ratio,
            wobble: wobble_vis,
        }
    }
}
