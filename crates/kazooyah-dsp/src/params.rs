//! Parameter descriptors, normalisation curves, enum modes, and lock-free atomic storage.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::presets::Preset;

/// Grouping matching the left-to-right signal flow of the instrument.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParamGroup {
    Kazoo,
    Filter,
    Delay,
    Output,
}

/// Mapping curve between plain DSP units and normalised `[0.0, 1.0]` host values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamCurve {
    Linear,
    Log,
    /// Power skew: `< 1.0` gives finer control near the bottom (e.g. `0.5` = quadratic).
    Skew(f32),
    Stepped,
}

/// Voice allocation mode for the kazoo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum VoiceMode {
    Poly = 0,
    MonoLegato = 1,
}

impl VoiceMode {
    pub const LABELS: &'static [&'static str] = &["Poly", "Mono Legato"];

    pub fn from_plain(v: f32) -> Self {
        if v.round() as i32 >= 1 {
            Self::MonoLegato
        } else {
            Self::Poly
        }
    }

    pub fn as_f32(self) -> f32 {
        self as u8 as f32
    }
}

/// Tape delay read-head configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum HeadMode {
    SingleShort = 0,
    SingleLong = 1,
    DualRhythmic = 2,
    MultiHeadLush = 3,
    StereoPingPong = 4,
}

impl HeadMode {
    pub const LABELS: &'static [&'static str] = &[
        "Single Short",
        "Single Long",
        "Dual Rhythmic",
        "Multi-Head Lush",
        "Stereo Ping-Pong",
    ];

    pub fn from_plain(v: f32) -> Self {
        match v.round().clamp(0.0, 4.0) as u8 {
            0 => Self::SingleShort,
            1 => Self::SingleLong,
            2 => Self::DualRhythmic,
            3 => Self::MultiHeadLush,
            _ => Self::StereoPingPong,
        }
    }

    pub fn as_f32(self) -> f32 {
        self as u8 as f32
    }
}

/// Optional BPM-synchronised delay time division.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SyncDivision {
    Free = 0,
    Eighth = 1,
    EighthTriplet = 2,
    EighthDotted = 3,
    Quarter = 4,
    QuarterTriplet = 5,
    QuarterDotted = 6,
    Half = 7,
}

impl SyncDivision {
    pub const LABELS: &'static [&'static str] = &[
        "Free", "1/8", "1/8T", "1/8D", "1/4", "1/4T", "1/4D", "1/2",
    ];

    pub fn from_plain(v: f32) -> Self {
        match v.round().clamp(0.0, 7.0) as u8 {
            0 => Self::Free,
            1 => Self::Eighth,
            2 => Self::EighthTriplet,
            3 => Self::EighthDotted,
            4 => Self::Quarter,
            5 => Self::QuarterTriplet,
            6 => Self::QuarterDotted,
            _ => Self::Half,
        }
    }

    pub fn as_f32(self) -> f32 {
        self as u8 as f32
    }

    /// Returns the delay length in quarter-note beats, or `None` when free-running.
    pub fn beats(self) -> Option<f32> {
        match self {
            Self::Free => None,
            Self::Eighth => Some(0.5),
            Self::EighthTriplet => Some(1.0 / 3.0),
            Self::EighthDotted => Some(0.75),
            Self::Quarter => Some(1.0),
            Self::QuarterTriplet => Some(2.0 / 3.0),
            Self::QuarterDotted => Some(1.5),
            Self::Half => Some(2.0),
        }
    }
}

/// Static identifier for every automatable parameter in Kazooyah.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum ParamId {
    KazooVoiceMode = 0,
    KazooGlide = 1,
    KazooBuzz = 2,
    KazooBody = 3,
    KazooBreath = 4,
    KazooVowel = 5,
    KazooVibrato = 6,
    KazooAttack = 7,
    KazooRelease = 8,
    KazooMicWarmth = 9,
    KazooPreampDrive = 10,
    KazooAirRoom = 11,
    FilterCutoff = 12,
    FilterResonance = 13,
    FilterFuzz = 14,
    FilterEnvAmount = 15,
    FilterKeytrack = 16,
    DelayEnabled = 17,
    DelayHeadMode = 18,
    DelayTimeMs = 19,
    DelayBpmSync = 20,
    DelayFeedback = 21,
    DelayMix = 22,
    DelayWowFlutter = 23,
    DelayTapeAge = 24,
    DelayHiss = 25,
    OutputGainDb = 26,
}

impl ParamId {
    pub const COUNT: usize = 27;

    pub const ALL: [ParamId; Self::COUNT] = [
        Self::KazooVoiceMode,
        Self::KazooGlide,
        Self::KazooBuzz,
        Self::KazooBody,
        Self::KazooBreath,
        Self::KazooVowel,
        Self::KazooVibrato,
        Self::KazooAttack,
        Self::KazooRelease,
        Self::KazooMicWarmth,
        Self::KazooPreampDrive,
        Self::KazooAirRoom,
        Self::FilterCutoff,
        Self::FilterResonance,
        Self::FilterFuzz,
        Self::FilterEnvAmount,
        Self::FilterKeytrack,
        Self::DelayEnabled,
        Self::DelayHeadMode,
        Self::DelayTimeMs,
        Self::DelayBpmSync,
        Self::DelayFeedback,
        Self::DelayMix,
        Self::DelayWowFlutter,
        Self::DelayTapeAge,
        Self::DelayHiss,
        Self::OutputGainDb,
    ];

    #[inline(always)]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[inline(always)]
    pub fn descriptor(self) -> &'static ParamDescriptor {
        &PARAMS[self.index()]
    }

    #[inline(always)]
    pub fn string_id(self) -> &'static str {
        self.descriptor().string_id
    }

    #[inline(always)]
    pub fn name(self) -> &'static str {
        self.descriptor().name
    }

    #[inline(always)]
    pub fn short_name(self) -> &'static str {
        self.descriptor().short_name
    }

    #[inline(always)]
    pub fn group(self) -> ParamGroup {
        self.descriptor().group
    }

    #[inline(always)]
    pub fn default_plain(self) -> f32 {
        self.descriptor().default
    }

    #[inline(always)]
    pub fn clamp(self, plain: f32) -> f32 {
        self.descriptor().clamp(plain)
    }

    #[inline(always)]
    pub fn normalize(self, plain: f32) -> f32 {
        self.descriptor().normalize(plain)
    }

    #[inline(always)]
    pub fn denormalize(self, normalized: f32) -> f32 {
        self.descriptor().denormalize(normalized)
    }

    /// Formats a plain value for display (UI / plugin host thread only).
    pub fn format_plain(self, plain: f32) -> String {
        self.descriptor().format_plain(plain)
    }

    pub fn from_string_id(id: &str) -> Option<Self> {
        PARAMS.iter().find(|p| p.string_id == id).map(|p| p.id)
    }
}

/// Complete immutable metadata for one parameter.
#[derive(Clone, Copy, Debug)]
pub struct ParamDescriptor {
    pub id: ParamId,
    pub string_id: &'static str,
    pub name: &'static str,
    pub short_name: &'static str,
    pub group: ParamGroup,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub unit: &'static str,
    pub curve: ParamCurve,
    pub labels: &'static [&'static str],
}

const ON_OFF_LABELS: &[&str] = &["Off", "On"];

impl ParamDescriptor {
    #[inline(always)]
    pub fn clamp(&self, plain: f32) -> f32 {
        if !plain.is_finite() {
            return self.default;
        }
        let clamped = plain.clamp(self.min, self.max);
        if matches!(self.curve, ParamCurve::Stepped) {
            clamped.round().clamp(self.min, self.max)
        } else {
            clamped
        }
    }

    /// Converts a plain value to `[0.0, 1.0]`.
    #[inline(always)]
    pub fn normalize(&self, plain: f32) -> f32 {
        let p = self.clamp(plain);
        let span = self.max - self.min;
        if span <= 0.0 {
            return 0.0;
        }
        match self.curve {
            ParamCurve::Linear | ParamCurve::Stepped => ((p - self.min) / span).clamp(0.0, 1.0),
            ParamCurve::Log => {
                let min_pos = self.min.max(1.0e-5);
                let ratio = (self.max / min_pos).max(1.0 + 1.0e-5);
                ((p.max(min_pos) / min_pos).ln() / ratio.ln()).clamp(0.0, 1.0)
            }
            ParamCurve::Skew(gamma) => {
                let t = ((p - self.min) / span).clamp(0.0, 1.0);
                t.powf(gamma.max(0.05)).clamp(0.0, 1.0)
            }
        }
    }

    /// Converts a normalised `[0.0, 1.0]` value back to plain DSP units.
    #[inline(always)]
    pub fn denormalize(&self, normalized: f32) -> f32 {
        let n = if normalized.is_finite() {
            normalized.clamp(0.0, 1.0)
        } else {
            return self.default;
        };
        let span = self.max - self.min;
        let plain = match self.curve {
            ParamCurve::Linear => self.min + n * span,
            ParamCurve::Stepped => (self.min + n * span).round(),
            ParamCurve::Log => {
                let min_pos = self.min.max(1.0e-5);
                let ratio = (self.max / min_pos).max(1.0 + 1.0e-5);
                min_pos * ratio.powf(n)
            }
            ParamCurve::Skew(gamma) => self.min + n.powf(1.0 / gamma.max(0.05)) * span,
        };
        self.clamp(plain)
    }

    /// Formats a plain parameter value for human-readable UI/host display.
    pub fn format_plain(&self, plain: f32) -> String {
        let v = self.clamp(plain);
        if !self.labels.is_empty() {
            let idx = (v.round() as isize - self.min.round() as isize)
                .clamp(0, (self.labels.len() as isize) - 1) as usize;
            return self.labels[idx].to_string();
        }
        match self.unit {
            "Hz" => {
                if v >= 1000.0 {
                    format!("{:.2} kHz", v * 0.001)
                } else {
                    format!("{:.0} Hz", v)
                }
            }
            "ms" => {
                if v >= 1000.0 {
                    format!("{:.2} s", v * 0.001)
                } else if v >= 100.0 {
                    format!("{:.0} ms", v)
                } else {
                    format!("{:.1} ms", v)
                }
            }
            "dB" => format!("{:+.1} dB", v),
            "%" => {
                if self.min < 0.0 {
                    format!("{:+.0}%", v * 100.0)
                } else {
                    format!("{:.0}%", v * 100.0)
                }
            }
            _ => format!("{:.2}", v),
        }
    }
}

/// Canonical parameter table ordered identically to [`ParamId`].
pub const PARAMS: [ParamDescriptor; ParamId::COUNT] = [
    ParamDescriptor {
        id: ParamId::KazooVoiceMode,
        string_id: "kazoo.voice_mode",
        name: "Voice Mode",
        short_name: "Mode",
        group: ParamGroup::Kazoo,
        min: 0.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        curve: ParamCurve::Stepped,
        labels: VoiceMode::LABELS,
    },
    ParamDescriptor {
        id: ParamId::KazooGlide,
        string_id: "kazoo.glide",
        name: "Glide Time",
        short_name: "Glide",
        group: ParamGroup::Kazoo,
        min: 0.0,
        max: 500.0,
        default: 45.0,
        unit: "ms",
        curve: ParamCurve::Skew(0.5),
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::KazooBuzz,
        string_id: "kazoo.buzz",
        name: "Mirliton Buzz",
        short_name: "Buzz",
        group: ParamGroup::Kazoo,
        min: 0.0,
        max: 1.0,
        default: 0.62,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::KazooBody,
        string_id: "kazoo.body",
        name: "Body (Plastic to Brass)",
        short_name: "Body",
        group: ParamGroup::Kazoo,
        min: 0.0,
        max: 1.0,
        default: 0.68,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::KazooBreath,
        string_id: "kazoo.breath",
        name: "Breath Air",
        short_name: "Breath",
        group: ParamGroup::Kazoo,
        min: 0.0,
        max: 1.0,
        default: 0.22,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::KazooVowel,
        string_id: "kazoo.vowel",
        name: "Vowel (Hmm to Doo)",
        short_name: "Vowel",
        group: ParamGroup::Kazoo,
        min: 0.0,
        max: 1.0,
        default: 0.42,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::KazooVibrato,
        string_id: "kazoo.vibrato",
        name: "Vibrato Depth",
        short_name: "Vibrato",
        group: ParamGroup::Kazoo,
        min: 0.0,
        max: 1.0,
        default: 0.30,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::KazooAttack,
        string_id: "kazoo.attack",
        name: "Attack",
        short_name: "Attack",
        group: ParamGroup::Kazoo,
        min: 2.0,
        max: 400.0,
        default: 18.0,
        unit: "ms",
        curve: ParamCurve::Skew(0.45),
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::KazooRelease,
        string_id: "kazoo.release",
        name: "Release",
        short_name: "Release",
        group: ParamGroup::Kazoo,
        min: 15.0,
        max: 800.0,
        default: 110.0,
        unit: "ms",
        curve: ParamCurve::Skew(0.45),
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::KazooMicWarmth,
        string_id: "kazoo.mic_warmth",
        name: "Close-Mic Warmth",
        short_name: "Warmth",
        group: ParamGroup::Kazoo,
        min: 0.0,
        max: 1.0,
        default: 0.52,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::KazooPreampDrive,
        string_id: "kazoo.preamp_drive",
        name: "Mic Preamp",
        short_name: "Preamp",
        group: ParamGroup::Kazoo,
        min: 0.0,
        max: 1.0,
        default: 0.28,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::KazooAirRoom,
        string_id: "kazoo.air_room",
        name: "Close-Air Ambience",
        short_name: "Air",
        group: ParamGroup::Kazoo,
        min: 0.0,
        max: 1.0,
        default: 0.18,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::FilterCutoff,
        string_id: "filter.cutoff",
        name: "Filter Cutoff",
        short_name: "Cutoff",
        group: ParamGroup::Filter,
        min: 200.0,
        max: 18_000.0,
        default: 4_800.0,
        unit: "Hz",
        curve: ParamCurve::Log,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::FilterResonance,
        string_id: "filter.resonance",
        name: "Filter Resonance",
        short_name: "Reso",
        group: ParamGroup::Filter,
        min: 0.0,
        max: 1.0,
        default: 0.22,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::FilterFuzz,
        string_id: "filter.fuzz",
        name: "Fuzz Drive",
        short_name: "Fuzz",
        group: ParamGroup::Filter,
        min: 0.0,
        max: 1.0,
        default: 0.24,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::FilterEnvAmount,
        string_id: "filter.env_amount",
        name: "Breath to Cutoff",
        short_name: "Env>Cut",
        group: ParamGroup::Filter,
        min: -1.0,
        max: 1.0,
        default: 0.38,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::FilterKeytrack,
        string_id: "filter.keytrack",
        name: "Filter Keytrack",
        short_name: "Keytrk",
        group: ParamGroup::Filter,
        min: 0.0,
        max: 1.0,
        default: 0.45,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::DelayEnabled,
        string_id: "delay.enabled",
        name: "Tape Delay On",
        short_name: "Delay",
        group: ParamGroup::Delay,
        min: 0.0,
        max: 1.0,
        default: 1.0,
        unit: "",
        curve: ParamCurve::Stepped,
        labels: ON_OFF_LABELS,
    },
    ParamDescriptor {
        id: ParamId::DelayHeadMode,
        string_id: "delay.head_mode",
        name: "Head Mode",
        short_name: "Heads",
        group: ParamGroup::Delay,
        min: 0.0,
        max: 4.0,
        default: 2.0,
        unit: "",
        curve: ParamCurve::Stepped,
        labels: HeadMode::LABELS,
    },
    ParamDescriptor {
        id: ParamId::DelayTimeMs,
        string_id: "delay.time_ms",
        name: "Delay Time",
        short_name: "Time",
        group: ParamGroup::Delay,
        min: 30.0,
        max: 1_200.0,
        default: 320.0,
        unit: "ms",
        curve: ParamCurve::Log,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::DelayBpmSync,
        string_id: "delay.bpm_sync",
        name: "BPM Sync",
        short_name: "Sync",
        group: ParamGroup::Delay,
        min: 0.0,
        max: 7.0,
        default: 0.0,
        unit: "",
        curve: ParamCurve::Stepped,
        labels: SyncDivision::LABELS,
    },
    ParamDescriptor {
        id: ParamId::DelayFeedback,
        string_id: "delay.feedback",
        name: "Tape Feedback",
        short_name: "Fdbk",
        group: ParamGroup::Delay,
        min: 0.0,
        max: 1.10,
        default: 0.44,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::DelayMix,
        string_id: "delay.mix",
        name: "Delay Mix",
        short_name: "Mix",
        group: ParamGroup::Delay,
        min: 0.0,
        max: 1.0,
        default: 0.28,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::DelayWowFlutter,
        string_id: "delay.wow_flutter",
        name: "Wow & Flutter",
        short_name: "Wow",
        group: ParamGroup::Delay,
        min: 0.0,
        max: 1.0,
        default: 0.26,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::DelayTapeAge,
        string_id: "delay.tape_age",
        name: "Tape Age / Sat",
        short_name: "Age",
        group: ParamGroup::Delay,
        min: 0.0,
        max: 1.0,
        default: 0.35,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::DelayHiss,
        string_id: "delay.hiss",
        name: "Tape Hiss",
        short_name: "Hiss",
        group: ParamGroup::Delay,
        min: 0.0,
        max: 1.0,
        default: 0.12,
        unit: "%",
        curve: ParamCurve::Linear,
        labels: &[],
    },
    ParamDescriptor {
        id: ParamId::OutputGainDb,
        string_id: "output.gain_db",
        name: "Master Gain",
        short_name: "Output",
        group: ParamGroup::Output,
        min: -24.0,
        max: 12.0,
        default: 0.0,
        unit: "dB",
        curve: ParamCurve::Linear,
        labels: &[],
    },
];

/// Plain copyable snapshot of all parameter values for fast audio-block reads.
#[derive(Clone, Copy, Debug)]
pub struct ParamSnapshot {
    pub values: [f32; ParamId::COUNT],
}

impl ParamSnapshot {
    #[inline(always)]
    pub fn get(&self, id: ParamId) -> f32 {
        self.values[id.index()]
    }

    #[inline(always)]
    pub fn voice_mode(&self) -> VoiceMode {
        VoiceMode::from_plain(self.get(ParamId::KazooVoiceMode))
    }

    #[inline(always)]
    pub fn head_mode(&self) -> HeadMode {
        HeadMode::from_plain(self.get(ParamId::DelayHeadMode))
    }

    #[inline(always)]
    pub fn sync_division(&self) -> SyncDivision {
        SyncDivision::from_plain(self.get(ParamId::DelayBpmSync))
    }

    #[inline(always)]
    pub fn delay_enabled(&self) -> bool {
        self.get(ParamId::DelayEnabled) >= 0.5
    }
}

impl Default for ParamSnapshot {
    fn default() -> Self {
        let mut values = [0.0; ParamId::COUNT];
        for p in &PARAMS {
            values[p.id.index()] = p.default;
        }
        Self { values }
    }
}

/// Lock-free atomic parameter store shared between the UI, plugin host, and audio thread.
pub struct ParamState {
    values: [AtomicU32; ParamId::COUNT],
}

impl ParamState {
    pub fn new() -> Self {
        Self {
            values: std::array::from_fn(|i| AtomicU32::new(PARAMS[i].default.to_bits())),
        }
    }

    #[inline(always)]
    pub fn get(&self, id: ParamId) -> f32 {
        let raw = f32::from_bits(self.values[id.index()].load(Ordering::Relaxed));
        id.clamp(raw)
    }

    #[inline(always)]
    pub fn set(&self, id: ParamId, plain: f32) {
        let clamped = id.clamp(plain);
        self.values[id.index()].store(clamped.to_bits(), Ordering::Relaxed);
    }

    #[inline(always)]
    pub fn get_normalized(&self, id: ParamId) -> f32 {
        id.normalize(self.get(id))
    }

    #[inline(always)]
    pub fn set_normalized(&self, id: ParamId, normalized: f32) {
        self.set(id, id.denormalize(normalized));
    }

    #[inline(always)]
    pub fn snapshot(&self) -> ParamSnapshot {
        let mut values = [0.0; ParamId::COUNT];
        for id in ParamId::ALL {
            values[id.index()] = self.get(id);
        }
        ParamSnapshot { values }
    }

    pub fn apply_preset(&self, preset: &Preset) {
        for &(id, value) in preset.values {
            self.set(id, value);
        }
    }

    pub fn reset_defaults(&self) {
        for p in &PARAMS {
            self.set(p.id, p.default);
        }
    }
}

impl Default for ParamState {
    fn default() -> Self {
        Self::new()
    }
}
