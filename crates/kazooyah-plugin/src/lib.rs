//! CLAP, VST3, and AUv2 audio plugin wrapper for Kazooyah.

mod editor;
mod params;

use std::sync::Arc;

use kazooyah_dsp::{KazooyahEngine, MeterState, NoteEvent as DspNoteEvent, ParamState, UiEventQueue};
use nih_plug::prelude::*;
use params::KazooyahParams;

/// Fixed stack chunk size so arbitrarily large host audio blocks never allocate.
const CHUNK_FRAMES: usize = 256;

pub struct KazooyahPlugin {
    params: Arc<KazooyahParams>,
    shared_params: Arc<ParamState>,
    meters: Arc<MeterState>,
    ui_events: Arc<UiEventQueue>,
    engine: KazooyahEngine,
}

impl Default for KazooyahPlugin {
    fn default() -> Self {
        let params = Arc::new(KazooyahParams::default());
        let shared_params = Arc::new(ParamState::new());
        let meters = Arc::new(MeterState::new());
        let ui_events = Arc::new(UiEventQueue::new());
        params.sync_to_dsp(&shared_params);
        let engine = KazooyahEngine::new_with_shared(
            48_000.0,
            Arc::clone(&shared_params),
            Arc::clone(&meters),
            Arc::clone(&ui_events),
        );

        Self {
            params,
            shared_params,
            meters,
            ui_events,
            engine,
        }
    }
}

impl KazooyahPlugin {
    fn dispatch_host_event(&mut self, event: NoteEvent<()>) {
        match event {
            NoteEvent::NoteOn { note, velocity, .. } => {
                self.engine.handle_event(DspNoteEvent::NoteOn { note, velocity });
            }
            NoteEvent::NoteOff { note, .. } => {
                self.engine.handle_event(DspNoteEvent::NoteOff { note });
            }
            NoteEvent::Choke { note, .. } => {
                self.engine.handle_event(DspNoteEvent::NoteOff { note });
            }
            NoteEvent::PolyPressure { pressure, .. } => {
                self.engine.handle_event(DspNoteEvent::Aftertouch { value: pressure });
            }
            NoteEvent::MidiChannelPressure { pressure, .. } => {
                self.engine.handle_event(DspNoteEvent::Aftertouch { value: pressure });
            }
            NoteEvent::MidiPitchBend { value, .. } => {
                // `nih_plug` reports pitch bend in [0.0, 1.0] with 0.5 at centre.
                let bipolar = (value * 2.0 - 1.0).clamp(-1.0, 1.0);
                self.engine.handle_event(DspNoteEvent::PitchBend { value: bipolar });
            }
            NoteEvent::MidiCC { cc, value, .. } => match cc {
                1 => self.engine.handle_event(DspNoteEvent::ModWheel { value }),
                2 | 11 => self.engine.handle_event(DspNoteEvent::Breath { value }),
                120 | 123 => self.engine.handle_event(DspNoteEvent::AllNotesOff),
                _ => {}
            },
            _ => {}
        }
    }
}

impl Plugin for KazooyahPlugin {
    const NAME: &'static str = "Kazooyah";
    const VENDOR: &'static str = "Intellectronica";
    const URL: &'static str = "https://intellectronica.net";
    const EMAIL: &'static str = "eleanor@intellectronica.net";

    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        Some(Box::new(editor::KazooyahEditor::new(
            Arc::clone(&self.params),
            Arc::clone(&self.shared_params),
            Arc::clone(&self.meters),
            Arc::clone(&self.ui_events),
        )))
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.engine.set_sample_rate(buffer_config.sample_rate);
        self.params.sync_to_dsp(&self.shared_params);
        true
    }

    fn reset(&mut self) {
        self.engine.reset();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let num_samples = buffer.samples();
        if num_samples == 0 {
            return ProcessStatus::Normal;
        }

        if let Some(tempo) = context.transport().tempo {
            self.engine.set_tempo(tempo as f32);
        }

        self.params.sync_to_dsp(&self.shared_params);
        self.engine.drain_ui_events();

        let outputs = buffer.as_slice();
        if outputs.is_empty() {
            return ProcessStatus::Normal;
        }

        let mut left = [0.0_f32; CHUNK_FRAMES];
        let mut right = [0.0_f32; CHUNK_FRAMES];

        let mut next_event = context.next_event();
        let mut sample_idx = 0;

        while sample_idx < num_samples {
            while let Some(event) = next_event {
                if event.timing() as usize <= sample_idx {
                    self.dispatch_host_event(event);
                    next_event = context.next_event();
                } else {
                    break;
                }
            }

            let next_boundary = next_event
                .map(|ev| (ev.timing() as usize).min(num_samples))
                .unwrap_or(num_samples);
            let count = (next_boundary - sample_idx).min(CHUNK_FRAMES);
            if count == 0 {
                continue;
            }

            self.engine.process_stereo(&mut left[..count], &mut right[..count]);

            if outputs.len() >= 2 {
                outputs[0][sample_idx..sample_idx + count].copy_from_slice(&left[..count]);
                outputs[1][sample_idx..sample_idx + count].copy_from_slice(&right[..count]);
            } else {
                for i in 0..count {
                    outputs[0][sample_idx + i] = (left[i] + right[i]) * 0.5;
                }
            }

            sample_idx += count;
        }

        while let Some(event) = next_event {
            self.dispatch_host_event(event);
            next_event = context.next_event();
        }

        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for KazooyahPlugin {
    const CLAP_ID: &'static str = "net.intellectronica.kazooyah";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Expressive kazoo, fuzzy ladder filter, and analogue tape delay");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Stereo,
    ];
}

nih_export_clap!(KazooyahPlugin);
clap_wrapper::export_vst3!();
clap_wrapper::export_auv2!();
