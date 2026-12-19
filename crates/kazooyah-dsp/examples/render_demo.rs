//! Renders short WAV audition demos of Kazooyah presets for listening verification.
//!
//! Run with:
//! `cargo run --release --manifest-path crates/kazooyah-dsp/Cargo.toml --example render_demo`

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

use kazooyah_dsp::{KazooyahEngine, ParamId, PRESETS};

const SAMPLE_RATE: u32 = 48_000;
const BLOCK_SIZE: usize = 256;

fn write_wav_stereo_16(path: &Path, sample_rate: u32, left: &[f32], right: &[f32]) -> std::io::Result<()> {
    let frames = left.len().min(right.len());
    let data_bytes = (frames * 2 * 2) as u32;
    let file_size = 36 + data_bytes;

    let file = File::create(path)?;
    let mut w = BufWriter::new(file);

    w.write_all(b"RIFF")?;
    w.write_all(&file_size.to_le_bytes())?;
    w.write_all(b"WAVE")?;

    // fmt chunk
    w.write_all(b"fmt ")?;
    w.write_all(&16_u32.to_le_bytes())?; // PCM chunk size
    w.write_all(&1_u16.to_le_bytes())?; // PCM format
    w.write_all(&2_u16.to_le_bytes())?; // Stereo
    w.write_all(&sample_rate.to_le_bytes())?;
    w.write_all(&(sample_rate * 4).to_le_bytes())?; // Byte rate
    w.write_all(&4_u16.to_le_bytes())?; // Block align
    w.write_all(&16_u16.to_le_bytes())?; // Bits per sample

    // data chunk
    w.write_all(b"data")?;
    w.write_all(&data_bytes.to_le_bytes())?;

    for i in 0..frames {
        let sl = (left[i].clamp(-1.0, 1.0) * 32_767.0) as i16;
        let sr = (right[i].clamp(-1.0, 1.0) * 32_767.0) as i16;
        w.write_all(&sl.to_le_bytes())?;
        w.write_all(&sr.to_le_bytes())?;
    }
    w.flush()
}

fn render_frames(engine: &mut KazooyahEngine, frames: usize, out_l: &mut Vec<f32>, out_r: &mut Vec<f32>) {
    let mut bl = [0.0_f32; BLOCK_SIZE];
    let mut br = [0.0_f32; BLOCK_SIZE];
    let mut rem = frames;
    while rem > 0 {
        let n = rem.min(BLOCK_SIZE);
        engine.process_stereo(&mut bl[..n], &mut br[..n]);
        out_l.extend_from_slice(&bl[..n]);
        out_r.extend_from_slice(&br[..n]);
        rem -= n;
    }
}

fn render_melody(engine: &mut KazooyahEngine, tail_secs: f32) -> (Vec<f32>, Vec<f32>) {
    let sr = SAMPLE_RATE as f32;
    let mut l = Vec::new();
    let mut r = Vec::new();
    // Playful cheeky kazoo motif (MIDI note, velocity, hold_s, gap_s)
    let motif = [
        (60_u8, 0.72_f32, 0.24_f32, 0.06_f32),
        (64, 0.88, 0.24, 0.06),
        (67, 0.94, 0.36, 0.08),
        (69, 0.68, 0.18, 0.05),
        (67, 0.92, 0.55, 0.18),
    ];
    for (note, vel, hold, gap) in motif {
        engine.note_on(note, vel);
        render_frames(engine, (hold * sr) as usize, &mut l, &mut r);
        engine.note_off(note);
        render_frames(engine, (gap * sr) as usize, &mut l, &mut r);
    }
    // Brief warm major chord to showcase polyphony.
    for note in [60_u8, 64, 67, 71] {
        engine.note_on(note, 0.75);
    }
    render_frames(engine, (0.9 * sr) as usize, &mut l, &mut r);
    engine.all_notes_off();
    render_frames(engine, (tail_secs * sr) as usize, &mut l, &mut r);
    (l, r)
}

fn main() -> std::io::Result<()> {
    let out_dir = Path::new("/tmp/kazooyah-demos");
    fs::create_dir_all(out_dir)?;

    let showcases = [
        (0_usize, "01_classic_brass_kazoo.wav", 2.0_f32),
        (1, "02_plastic_pocket_buzz.wav", 1.5),
        (2, "03_velvet_tape_dub.wav", 3.5),
        (3, "04_warm_fuzzy_horn.wav", 2.2),
        (4, "05_space_echo_mirliton.wav", 3.2),
        (6, "07_self_oscillating_cloud.wav", 4.5),
    ];

    for (preset_idx, filename, tail) in showcases {
        let mut engine = KazooyahEngine::new(SAMPLE_RATE as f32);
        engine.apply_preset(preset_idx);
        let (l, r) = render_melody(&mut engine, tail);
        let path = out_dir.join(filename);
        write_wav_stereo_16(&path, SAMPLE_RATE, &l, &r)?;
        let peak = l
            .iter()
            .chain(r.iter())
            .fold(0.0_f32, |a, &b| a.max(b.abs()));
        println!("Rendered {} ({}) — {:.2}s, peak {:.3}", filename, PRESETS[preset_idx].name, l.len() as f32 / SAMPLE_RATE as f32, peak);
    }

    // Bonus: dramatic tape delay pitch-swoop showcase.
    let mut engine = KazooyahEngine::new(SAMPLE_RATE as f32);
    engine.apply_preset(2);
    let mut l = Vec::new();
    let mut r = Vec::new();
    engine.note_on(64, 0.9);
    render_frames(&mut engine, (0.35 * SAMPLE_RATE as f32) as usize, &mut l, &mut r);
    engine.note_off(64);
    for step in 0..80 {
        let ms = if step < 40 {
            490.0 - (step as f32) * 8.0
        } else {
            170.0 + ((step - 40) as f32) * 14.0
        };
        engine.set_param(ParamId::DelayTimeMs, ms);
        render_frames(&mut engine, (0.04 * SAMPLE_RATE as f32) as usize, &mut l, &mut r);
    }
    render_frames(&mut engine, (1.5 * SAMPLE_RATE as f32) as usize, &mut l, &mut r);
    let path = out_dir.join("08_tape_swoop_demo.wav");
    write_wav_stereo_16(&path, SAMPLE_RATE, &l, &r)?;
    println!("Rendered 08_tape_swoop_demo.wav — {:.2}s", l.len() as f32 / SAMPLE_RATE as f32);

    Ok(())
}
