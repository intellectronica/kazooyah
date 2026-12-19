//! Real-time-safe `cpal` audio output driver for the standalone Kazooyah application.

use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use kazooyah_dsp::{KazooyahEngine, MeterState, ParamState, UiEventQueue};

use crate::midi::MidiEventQueue;

/// Fixed chunk size processed on the stack so arbitrarily large hardware buffers
/// never allocate inside the audio callback.
const CHUNK_FRAMES: usize = 256;

/// Keeps the live audio output stream running until dropped.
pub struct AudioHandle {
    _stream: Stream,
}

impl AudioHandle {
    /// Opens the default system audio output device and starts rendering Kazooyah.
    pub fn start(
        params: Arc<ParamState>,
        meters: Arc<MeterState>,
        ui_events: Arc<UiEventQueue>,
        midi_queues: Vec<Arc<MidiEventQueue>>,
    ) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "no default audio output device found".to_owned())?;

        let supported = device
            .default_output_config()
            .map_err(|e| format!("failed to query default output config: {e}"))?;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let sample_rate = config.sample_rate as f32;
        let channels = config.channels as usize;

        if channels == 0 {
            return Err("output device reported zero channels".to_owned());
        }

        let mut engine = KazooyahEngine::new_with_shared(sample_rate, params, meters, ui_events);
        engine.set_sample_rate(sample_rate);

        let err_fn = |err| {
            eprintln!("kazooyah: audio stream error: {err}");
        };

        let stream = match sample_format {
            SampleFormat::F32 => build_stream::<f32>(device, config, channels, engine, midi_queues, err_fn)?,
            SampleFormat::I16 => build_stream::<i16>(device, config, channels, engine, midi_queues, err_fn)?,
            SampleFormat::U16 => build_stream::<u16>(device, config, channels, engine, midi_queues, err_fn)?,
            SampleFormat::I32 => build_stream::<i32>(device, config, channels, engine, midi_queues, err_fn)?,
            SampleFormat::F64 => build_stream::<f64>(device, config, channels, engine, midi_queues, err_fn)?,
            other => return Err(format!("unsupported audio sample format: {other:?}")),
        };

        stream
            .play()
            .map_err(|e| format!("failed to start audio output stream: {e}"))?;

        eprintln!(
            "kazooyah: audio output started ({} Hz, {} ch, {:?})",
            sample_rate, channels, sample_format
        );

        Ok(Self { _stream: stream })
    }
}

fn build_stream<T>(
    device: cpal::Device,
    config: StreamConfig,
    channels: usize,
    mut engine: KazooyahEngine,
    midi_queues: Vec<Arc<MidiEventQueue>>,
    err_fn: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                // Drain UI and MIDI events without locks or allocations.
                engine.drain_ui_events();
                for queue in &midi_queues {
                    while let Some(ev) = queue.pop() {
                        engine.handle_event(ev);
                    }
                }

                let mut left = [0.0_f32; CHUNK_FRAMES];
                let mut right = [0.0_f32; CHUNK_FRAMES];

                let mut offset = 0;
                let total_frames = data.len() / channels;
                while offset < total_frames {
                    let count = (total_frames - offset).min(CHUNK_FRAMES);
                    engine.process_stereo(&mut left[..count], &mut right[..count]);

                    for i in 0..count {
                        let frame_start = (offset + i) * channels;
                        let frame = &mut data[frame_start..frame_start + channels];
                        match channels {
                            1 => {
                                let mono = (left[i] + right[i]) * 0.5;
                                frame[0] = T::from_sample(mono);
                            }
                            2 => {
                                frame[0] = T::from_sample(left[i]);
                                frame[1] = T::from_sample(right[i]);
                            }
                            _ => {
                                frame[0] = T::from_sample(left[i]);
                                frame[1] = T::from_sample(right[i]);
                                for sample in &mut frame[2..] {
                                    *sample = T::EQUILIBRIUM;
                                }
                            }
                        }
                    }

                    offset += count;
                }
            },
            err_fn,
            None,
        )
        .map_err(|e| format!("failed to build output stream: {e}"))
}
