//! Bi-directional `nih_plug` parameter definitions for all 27 `kazooyah-dsp` parameters.
//!
//! Continuous parameters store normalised `[0.0, 1.0]` values inside `nih_plug` so host
//! automation uses the exact same `Log`/`Skew`/`Linear` curves as `kazooyah-dsp` with
//! human-readable plain-unit formatting and parsing.

use std::sync::Arc;

use kazooyah_dsp::{ParamId, ParamState, PARAMS};
use nih_plug::prelude::*;

fn make_norm_param(id: ParamId) -> FloatParam {
    let desc = id.descriptor();
    let default_norm = desc.normalize(desc.default);
    FloatParam::new(desc.name, default_norm, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_value_to_string(Arc::new(move |norm| {
            let plain = id.denormalize(norm);
            id.format_plain(plain)
        }))
        .with_string_to_value(Arc::new(move |text| {
            let trimmed = text.trim();
            let lower = trimmed.to_ascii_lowercase();
            let desc = id.descriptor();
            let numeric = if desc.unit == "Hz" && lower.ends_with("khz") {
                lower
                    .trim_end_matches("khz")
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .map(|v| v * 1000.0)
            } else if desc.unit == "ms" && lower.ends_with('s') && !lower.ends_with("ms") {
                lower
                    .trim_end_matches('s')
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .map(|v| v * 1000.0)
            } else if desc.unit == "%" {
                lower
                    .trim_end_matches('%')
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .map(|v| v * 0.01)
            } else {
                lower
                    .trim_end_matches("hz")
                    .trim_end_matches("ms")
                    .trim_end_matches("db")
                    .trim()
                    .parse::<f32>()
                    .ok()
            };
            numeric.map(|plain| id.normalize(plain))
        }))
}

fn make_stepped_param(id: ParamId) -> IntParam {
    let desc = id.descriptor();
    IntParam::new(
        desc.name,
        desc.default.round() as i32,
        IntRange::Linear {
            min: desc.min.round() as i32,
            max: desc.max.round() as i32,
        },
    )
    .with_value_to_string(Arc::new(move |v| id.format_plain(v as f32)))
    .with_string_to_value(Arc::new(move |text| {
        let lower = text.trim().to_ascii_lowercase();
        let desc = id.descriptor();
        desc.labels
            .iter()
            .position(|label| label.eq_ignore_ascii_case(&lower))
            .map(|idx| desc.min.round() as i32 + idx as i32)
            .or_else(|| lower.parse::<i32>().ok())
    }))
}

#[derive(Params)]
pub struct KazooyahParams {
    #[id = "kazoo.voice_mode"]
    pub kazoo_voice_mode: IntParam,
    #[id = "kazoo.glide"]
    pub kazoo_glide: FloatParam,
    #[id = "kazoo.buzz"]
    pub kazoo_buzz: FloatParam,
    #[id = "kazoo.body"]
    pub kazoo_body: FloatParam,
    #[id = "kazoo.breath"]
    pub kazoo_breath: FloatParam,
    #[id = "kazoo.vowel"]
    pub kazoo_vowel: FloatParam,
    #[id = "kazoo.vibrato"]
    pub kazoo_vibrato: FloatParam,
    #[id = "kazoo.attack"]
    pub kazoo_attack: FloatParam,
    #[id = "kazoo.release"]
    pub kazoo_release: FloatParam,
    #[id = "kazoo.mic_warmth"]
    pub kazoo_mic_warmth: FloatParam,
    #[id = "kazoo.preamp_drive"]
    pub kazoo_preamp_drive: FloatParam,
    #[id = "kazoo.air_room"]
    pub kazoo_air_room: FloatParam,

    #[id = "filter.cutoff"]
    pub filter_cutoff: FloatParam,
    #[id = "filter.resonance"]
    pub filter_resonance: FloatParam,
    #[id = "filter.fuzz"]
    pub filter_fuzz: FloatParam,
    #[id = "filter.env_amount"]
    pub filter_env_amount: FloatParam,
    #[id = "filter.keytrack"]
    pub filter_keytrack: FloatParam,

    #[id = "delay.enabled"]
    pub delay_enabled: BoolParam,
    #[id = "delay.head_mode"]
    pub delay_head_mode: IntParam,
    #[id = "delay.time_ms"]
    pub delay_time_ms: FloatParam,
    #[id = "delay.bpm_sync"]
    pub delay_bpm_sync: IntParam,
    #[id = "delay.feedback"]
    pub delay_feedback: FloatParam,
    #[id = "delay.mix"]
    pub delay_mix: FloatParam,
    #[id = "delay.wow_flutter"]
    pub delay_wow_flutter: FloatParam,
    #[id = "delay.tape_age"]
    pub delay_tape_age: FloatParam,
    #[id = "delay.hiss"]
    pub delay_hiss: FloatParam,

    #[id = "output.gain_db"]
    pub output_gain_db: FloatParam,
}

impl Default for KazooyahParams {
    fn default() -> Self {
        let delay_desc = ParamId::DelayEnabled.descriptor();
        Self {
            kazoo_voice_mode: make_stepped_param(ParamId::KazooVoiceMode),
            kazoo_glide: make_norm_param(ParamId::KazooGlide),
            kazoo_buzz: make_norm_param(ParamId::KazooBuzz),
            kazoo_body: make_norm_param(ParamId::KazooBody),
            kazoo_breath: make_norm_param(ParamId::KazooBreath),
            kazoo_vowel: make_norm_param(ParamId::KazooVowel),
            kazoo_vibrato: make_norm_param(ParamId::KazooVibrato),
            kazoo_attack: make_norm_param(ParamId::KazooAttack),
            kazoo_release: make_norm_param(ParamId::KazooRelease),
            kazoo_mic_warmth: make_norm_param(ParamId::KazooMicWarmth),
            kazoo_preamp_drive: make_norm_param(ParamId::KazooPreampDrive),
            kazoo_air_room: make_norm_param(ParamId::KazooAirRoom),

            filter_cutoff: make_norm_param(ParamId::FilterCutoff),
            filter_resonance: make_norm_param(ParamId::FilterResonance),
            filter_fuzz: make_norm_param(ParamId::FilterFuzz),
            filter_env_amount: make_norm_param(ParamId::FilterEnvAmount),
            filter_keytrack: make_norm_param(ParamId::FilterKeytrack),

            delay_enabled: BoolParam::new(delay_desc.name, delay_desc.default >= 0.5),
            delay_head_mode: make_stepped_param(ParamId::DelayHeadMode),
            delay_time_ms: make_norm_param(ParamId::DelayTimeMs),
            delay_bpm_sync: make_stepped_param(ParamId::DelayBpmSync),
            delay_feedback: make_norm_param(ParamId::DelayFeedback),
            delay_mix: make_norm_param(ParamId::DelayMix),
            delay_wow_flutter: make_norm_param(ParamId::DelayWowFlutter),
            delay_tape_age: make_norm_param(ParamId::DelayTapeAge),
            delay_hiss: make_norm_param(ParamId::DelayHiss),

            output_gain_db: make_norm_param(ParamId::OutputGainDb),
        }
    }
}

impl KazooyahParams {
    /// Copies all 27 host parameter values into the lock-free `kazooyah-dsp` store.
    #[inline]
    pub fn sync_to_dsp(&self, target: &ParamState) {
        for desc in &PARAMS {
            target.set(desc.id, self.plain_value(desc.id));
        }
    }

    /// Reads the current host parameter value in plain DSP units.
    #[inline]
    pub fn plain_value(&self, id: ParamId) -> f32 {
        match id {
            ParamId::KazooVoiceMode => self.kazoo_voice_mode.value() as f32,
            ParamId::KazooGlide => id.denormalize(self.kazoo_glide.value()),
            ParamId::KazooBuzz => id.denormalize(self.kazoo_buzz.value()),
            ParamId::KazooBody => id.denormalize(self.kazoo_body.value()),
            ParamId::KazooBreath => id.denormalize(self.kazoo_breath.value()),
            ParamId::KazooVowel => id.denormalize(self.kazoo_vowel.value()),
            ParamId::KazooVibrato => id.denormalize(self.kazoo_vibrato.value()),
            ParamId::KazooAttack => id.denormalize(self.kazoo_attack.value()),
            ParamId::KazooRelease => id.denormalize(self.kazoo_release.value()),
            ParamId::KazooMicWarmth => id.denormalize(self.kazoo_mic_warmth.value()),
            ParamId::KazooPreampDrive => id.denormalize(self.kazoo_preamp_drive.value()),
            ParamId::KazooAirRoom => id.denormalize(self.kazoo_air_room.value()),
            ParamId::FilterCutoff => id.denormalize(self.filter_cutoff.value()),
            ParamId::FilterResonance => id.denormalize(self.filter_resonance.value()),
            ParamId::FilterFuzz => id.denormalize(self.filter_fuzz.value()),
            ParamId::FilterEnvAmount => id.denormalize(self.filter_env_amount.value()),
            ParamId::FilterKeytrack => id.denormalize(self.filter_keytrack.value()),
            ParamId::DelayEnabled => {
                if self.delay_enabled.value() {
                    1.0
                } else {
                    0.0
                }
            }
            ParamId::DelayHeadMode => self.delay_head_mode.value() as f32,
            ParamId::DelayTimeMs => id.denormalize(self.delay_time_ms.value()),
            ParamId::DelayBpmSync => self.delay_bpm_sync.value() as f32,
            ParamId::DelayFeedback => id.denormalize(self.delay_feedback.value()),
            ParamId::DelayMix => id.denormalize(self.delay_mix.value()),
            ParamId::DelayWowFlutter => id.denormalize(self.delay_wow_flutter.value()),
            ParamId::DelayTapeAge => id.denormalize(self.delay_tape_age.value()),
            ParamId::DelayHiss => id.denormalize(self.delay_hiss.value()),
            ParamId::OutputGainDb => id.denormalize(self.output_gain_db.value()),
        }
    }

    /// Returns the raw `nih_plug` parameter pointer for host automation gestures.
    pub fn param_ptr(&self, id: ParamId) -> ParamPtr {
        // `self` owns every parameter field and `GuiContext` only uses the pointer
        // while the plugin instance (and thus `Arc<KazooyahParams>`) is alive.
        match id {
            ParamId::KazooVoiceMode => self.kazoo_voice_mode.as_ptr(),
            ParamId::KazooGlide => self.kazoo_glide.as_ptr(),
            ParamId::KazooBuzz => self.kazoo_buzz.as_ptr(),
            ParamId::KazooBody => self.kazoo_body.as_ptr(),
            ParamId::KazooBreath => self.kazoo_breath.as_ptr(),
            ParamId::KazooVowel => self.kazoo_vowel.as_ptr(),
            ParamId::KazooVibrato => self.kazoo_vibrato.as_ptr(),
            ParamId::KazooAttack => self.kazoo_attack.as_ptr(),
            ParamId::KazooRelease => self.kazoo_release.as_ptr(),
            ParamId::KazooMicWarmth => self.kazoo_mic_warmth.as_ptr(),
            ParamId::KazooPreampDrive => self.kazoo_preamp_drive.as_ptr(),
            ParamId::KazooAirRoom => self.kazoo_air_room.as_ptr(),
            ParamId::FilterCutoff => self.filter_cutoff.as_ptr(),
            ParamId::FilterResonance => self.filter_resonance.as_ptr(),
            ParamId::FilterFuzz => self.filter_fuzz.as_ptr(),
            ParamId::FilterEnvAmount => self.filter_env_amount.as_ptr(),
            ParamId::FilterKeytrack => self.filter_keytrack.as_ptr(),
            ParamId::DelayEnabled => self.delay_enabled.as_ptr(),
            ParamId::DelayHeadMode => self.delay_head_mode.as_ptr(),
            ParamId::DelayTimeMs => self.delay_time_ms.as_ptr(),
            ParamId::DelayBpmSync => self.delay_bpm_sync.as_ptr(),
            ParamId::DelayFeedback => self.delay_feedback.as_ptr(),
            ParamId::DelayMix => self.delay_mix.as_ptr(),
            ParamId::DelayWowFlutter => self.delay_wow_flutter.as_ptr(),
            ParamId::DelayTapeAge => self.delay_tape_age.as_ptr(),
            ParamId::DelayHiss => self.delay_hiss.as_ptr(),
            ParamId::OutputGainDb => self.output_gain_db.as_ptr(),
        }
    }
}
