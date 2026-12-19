//! Real-time-safe DSP maths helpers, filters, nonlinearities, and deterministic noise.

use std::f32::consts::{PI, TAU};

/// Removes NaN, infinity, and denormal values so feedback loops stay numerically safe.
#[inline(always)]
pub fn sanitize(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1.0e-24 {
        0.0
    } else {
        x
    }
}

/// Converts a fractional MIDI note number to frequency in Hz (A4 = 440 Hz).
#[inline(always)]
pub fn midi_to_hz(note: f32) -> f32 {
    440.0 * (2.0_f32).powf((note - 69.0) * (1.0 / 12.0))
}

/// Converts decibels to linear gain.
#[inline(always)]
pub fn db_to_lin(db: f32) -> f32 {
    if db <= -120.0 {
        0.0
    } else {
        (10.0_f32).powf(db * 0.05)
    }
}

/// Converts linear amplitude to decibels with a safe floor.
#[inline(always)]
pub fn lin_to_db(lin: f32) -> f32 {
    let clamped = lin.max(1.0e-6);
    20.0 * clamped.log10()
}

/// Fast, smooth `tanh` approximation that is C1-continuous and bounded to `[-1, 1]`.
#[inline(always)]
pub fn fast_tanh(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let x = x.clamp(-6.0, 6.0);
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

/// True-feeling soft limiter with unity gain near zero and smooth saturation past `threshold`.
#[inline(always)]
pub fn soft_limit(x: f32, threshold: f32) -> f32 {
    let x = sanitize(x);
    let abs = x.abs();
    if abs <= threshold {
        return x;
    }
    let headroom = (1.0 - threshold).max(0.05);
    let excess = (abs - threshold) / headroom;
    let shaped = threshold + headroom * fast_tanh(excess);
    x.signum() * shaped
}

/// Asymmetric valve/optical preamp saturation generating warm even and odd harmonics.
#[inline(always)]
pub fn asymmetric_tube(x: f32, drive: f32) -> f32 {
    let x = sanitize(x);
    let g = 1.0 + drive * 3.8;
    let bias = drive * 0.14;
    let driven = x * g + bias;
    let sat = fast_tanh(driven) - fast_tanh(bias);
    // Gentle gain compensation keeps knob sweeps musically balanced.
    sat * (1.0 / (1.0 + drive * 0.85))
}

/// Mirliton membrane buzzing nonlinearity.
///
/// Quiet excitation passes through almost linearly (soft warm hum), while stronger
/// breath drives an asymmetric rim-slap fold and harmonic bite reminiscent of taut
/// waxed paper buzzing inside a hollow kazoo turret.
#[inline(always)]
pub fn mirliton_buzz(x: f32, drive: f32) -> f32 {
    let x = sanitize(x);
    let pre = x * (1.2 + drive * 6.8);
    // Asymmetric rim-slap: positive half snaps sharply against the turret edge.
    let bias = drive * 0.28;
    let slap = if pre > 0.08 {
        let over = pre - 0.08;
        0.08 + fast_tanh(over * (2.2 + drive * 1.9)) * 0.62
            - 0.26 * drive * (over * (3.1 + drive * 1.4)).sin() * fast_tanh(over * 1.1)
    } else {
        pre * 1.15
    };
    let shaped = fast_tanh(slap + bias) - fast_tanh(bias);
    // Half-wave/abs membrane ripple gives the unmistakable reedy kazoo buzz (h2..h9).
    let ripple = (pre * 1.85).sin() * fast_tanh(pre.abs() * 0.9) * 0.55;
    let reed = fast_tanh(pre.abs() * 1.65) * 0.55 * pre.signum();
    let buzz_layer = shaped * 0.52 + ripple * 0.34 + reed * 0.24;
    let wet = drive.clamp(0.0, 1.0);
    let out = shaped * (1.0 - 0.58 * wet) + buzz_layer * (0.95 * wet);
    sanitize(out / (1.0 + drive * 0.42))
}

/// Asymmetric soft-fuzz saturation used in the ZDF ladder filter pre-drive.
#[inline(always)]
pub fn soft_fuzz(x: f32, fuzz: f32) -> f32 {
    if fuzz <= 0.0005 {
        return sanitize(x);
    }
    let x = sanitize(x);
    let gain = 1.0 + fuzz * 7.5;
    let bias = fuzz * 0.18;
    let y = x * gain + bias;
    // Slight germanium-style knee asymmetry.
    let sat = if y >= 0.0 {
        fast_tanh(y * 1.05)
    } else {
        fast_tanh(y * 0.88) * 1.04
    };
    let dc_comp = fast_tanh(bias * 1.05);
    let out = sat - dc_comp;
    // Add gentle odd-harmonic edge as fuzz rises.
    let edge = out - 0.16 * fuzz * out * out * out;
    sanitize(edge * (1.0 / (1.0 + fuzz * 1.05)))
}

/// 4-point cubic Hermite interpolation for smooth fractional tape delay reads.
#[inline(always)]
pub fn hermite4(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    sanitize(((c3 * t + c2) * t + c1) * t + c0)
}

/// Simple exponential parameter smoother.
#[derive(Clone, Copy, Debug)]
pub struct Smoother {
    value: f32,
    coeff: f32,
}

impl Smoother {
    pub fn new(initial: f32, time_ms: f32, sample_rate: f32) -> Self {
        let mut s = Self {
            value: initial,
            coeff: 1.0,
        };
        s.set_time_ms(time_ms, sample_rate);
        s
    }

    pub fn set_time_ms(&mut self, time_ms: f32, sample_rate: f32) {
        let sr = sample_rate.max(8_000.0);
        let tau = (time_ms.max(0.05) * 0.001) * sr;
        self.coeff = 1.0 - (-1.0 / tau).exp();
    }

    pub fn snap(&mut self, target: f32) {
        self.value = sanitize(target);
    }

    #[inline(always)]
    pub fn next(&mut self, target: f32) -> f32 {
        self.value += self.coeff * (target - self.value);
        self.value = sanitize(self.value);
        self.value
    }

    #[inline(always)]
    pub fn current(&self) -> f32 {
        self.value
    }
}

/// First-order one-pole low-pass filter.
#[derive(Clone, Copy, Debug, Default)]
pub struct OnePoleLp {
    z1: f32,
    coeff: f32,
}

impl OnePoleLp {
    pub fn new(cutoff_hz: f32, sample_rate: f32) -> Self {
        let mut f = Self::default();
        f.set_cutoff(cutoff_hz, sample_rate);
        f
    }

    pub fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate: f32) {
        let fc = cutoff_hz.clamp(10.0, sample_rate * 0.48);
        self.coeff = 1.0 - (-TAU * fc / sample_rate.max(8_000.0)).exp();
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
    }

    #[inline(always)]
    pub fn process(&mut self, x: f32) -> f32 {
        self.z1 += self.coeff * (sanitize(x) - self.z1);
        self.z1 = sanitize(self.z1);
        self.z1
    }
}

/// First-order DC blocker (~18 Hz high-pass).
#[derive(Clone, Copy, Debug)]
pub struct DcBlocker {
    x1: f32,
    y1: f32,
    pole: f32,
}

impl DcBlocker {
    pub fn new(cutoff_hz: f32, sample_rate: f32) -> Self {
        let mut d = Self {
            x1: 0.0,
            y1: 0.0,
            pole: 0.995,
        };
        d.set_sample_rate(cutoff_hz, sample_rate);
        d
    }

    pub fn set_sample_rate(&mut self, cutoff_hz: f32, sample_rate: f32) {
        let fc = cutoff_hz.clamp(4.0, 120.0);
        self.pole = (-TAU * fc / sample_rate.max(8_000.0)).exp().clamp(0.9, 0.9999);
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline(always)]
    pub fn process(&mut self, x: f32) -> f32 {
        let x = sanitize(x);
        let y = x - self.x1 + self.pole * self.y1;
        self.x1 = x;
        self.y1 = sanitize(y);
        self.y1
    }
}

/// Transposed Direct Form II RBJ biquad filter.
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    s1: f32,
    s2: f32,
}

impl Biquad {
    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    #[inline(always)]
    pub fn process(&mut self, x: f32) -> f32 {
        let x = sanitize(x);
        let y = self.b0 * x + self.s1;
        self.s1 = sanitize(self.b1 * x - self.a1 * y + self.s2);
        self.s2 = sanitize(self.b2 * x - self.a2 * y);
        sanitize(y)
    }

    fn set_normalized(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        if a0.abs() < 1.0e-12 || !a0.is_finite() {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let inv = 1.0 / a0;
        self.b0 = b0 * inv;
        self.b1 = b1 * inv;
        self.b2 = b2 * inv;
        self.a1 = a1 * inv;
        self.a2 = a2 * inv;
    }

    pub fn set_lowpass(&mut self, freq_hz: f32, q: f32, sample_rate: f32) {
        let sr = sample_rate.max(8_000.0);
        let fc = freq_hz.clamp(15.0, sr * 0.48);
        let w0 = TAU * fc / sr;
        let (sin_w, cos_w) = w0.sin_cos();
        let alpha = sin_w / (2.0 * q.max(0.15));
        let b1 = 1.0 - cos_w;
        let b0 = b1 * 0.5;
        let b2 = b0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_highpass(&mut self, freq_hz: f32, q: f32, sample_rate: f32) {
        let sr = sample_rate.max(8_000.0);
        let fc = freq_hz.clamp(15.0, sr * 0.48);
        let w0 = TAU * fc / sr;
        let (sin_w, cos_w) = w0.sin_cos();
        let alpha = sin_w / (2.0 * q.max(0.15));
        let b0 = (1.0 + cos_w) * 0.5;
        let b1 = -(1.0 + cos_w);
        let b2 = b0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    /// Constant-0-dB-peak bandpass filter for formants and modal resonators.
    pub fn set_bandpass(&mut self, freq_hz: f32, q: f32, sample_rate: f32) {
        let sr = sample_rate.max(8_000.0);
        let fc = freq_hz.clamp(25.0, sr * 0.47);
        let w0 = TAU * fc / sr;
        let (sin_w, cos_w) = w0.sin_cos();
        let alpha = sin_w / (2.0 * q.max(0.25));
        let b0 = alpha;
        let b1 = 0.0;
        let b2 = -alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_peaking(&mut self, freq_hz: f32, q: f32, gain_db: f32, sample_rate: f32) {
        let sr = sample_rate.max(8_000.0);
        let fc = freq_hz.clamp(20.0, sr * 0.47);
        let a = (10.0_f32).powf(gain_db * 0.025);
        let w0 = TAU * fc / sr;
        let (sin_w, cos_w) = w0.sin_cos();
        let alpha = sin_w / (2.0 * q.max(0.2));
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha / a;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_low_shelf(&mut self, freq_hz: f32, slope: f32, gain_db: f32, sample_rate: f32) {
        let sr = sample_rate.max(8_000.0);
        let fc = freq_hz.clamp(20.0, sr * 0.45);
        let a = (10.0_f32).powf(gain_db * 0.025);
        let w0 = TAU * fc / sr;
        let (sin_w, cos_w) = w0.sin_cos();
        let alpha = sin_w * 0.5 * ((a + 1.0 / a) * (1.0 / slope.max(0.2) - 1.0) + 2.0).max(0.0).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_high_shelf(&mut self, freq_hz: f32, slope: f32, gain_db: f32, sample_rate: f32) {
        let sr = sample_rate.max(8_000.0);
        let fc = freq_hz.clamp(40.0, sr * 0.46);
        let a = (10.0_f32).powf(gain_db * 0.025);
        let w0 = TAU * fc / sr;
        let (sin_w, cos_w) = w0.sin_cos();
        let alpha = sin_w * 0.5 * ((a + 1.0 / a) * (1.0 / slope.max(0.2) - 1.0) + 2.0).max(0.0).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }
}

/// Fast deterministic XorShift32 PRNG for breath noise, tape hiss, and organic drift.
#[derive(Clone, Copy, Debug)]
pub struct XorShift32 {
    state: u32,
}

impl XorShift32 {
    pub fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x6D2B_79F5 } else { seed },
        }
    }

    #[inline(always)]
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    /// Returns a white-noise sample in `[-1.0, 1.0]`.
    #[inline(always)]
    pub fn next_bipolar(&mut self) -> f32 {
        let raw = (self.next_u32() as f32) * (1.0 / (u32::MAX as f32));
        raw * 2.0 - 1.0
    }
}

/// Lightweight linear-interpolated Hann/cosine window helper.
#[inline(always)]
pub fn equal_power_pan(pan: f32) -> (f32, f32) {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * 0.25 * PI;
    (angle.cos(), angle.sin())
}
