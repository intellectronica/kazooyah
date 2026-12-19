//! Cross-platform MIDI input parsing and lock-free SPSC queues for standalone playback.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use kazooyah_dsp::NoteEvent;
use midir::{Ignore, MidiInput, MidiInputConnection};

const MIDI_QUEUE_CAPACITY: usize = 256;
const MIDI_QUEUE_MASK: usize = MIDI_QUEUE_CAPACITY - 1;
const MAX_MIDI_PORTS: usize = 16;

/// Lock-free fixed-capacity single-producer single-consumer queue for MIDI events.
pub struct MidiEventQueue {
    write_idx: AtomicUsize,
    read_idx: AtomicUsize,
    slots: [AtomicU64; MIDI_QUEUE_CAPACITY],
}

impl MidiEventQueue {
    pub fn new() -> Self {
        Self {
            write_idx: AtomicUsize::new(0),
            read_idx: AtomicUsize::new(0),
            slots: std::array::from_fn(|_| AtomicU64::new(0)),
        }
    }

    #[inline(always)]
    pub fn push(&self, event: NoteEvent) -> bool {
        let write = self.write_idx.load(Ordering::Relaxed);
        let read = self.read_idx.load(Ordering::Acquire);
        if write.wrapping_sub(read) >= MIDI_QUEUE_CAPACITY {
            return false;
        }
        self.slots[write & MIDI_QUEUE_MASK].store(pack_event(event), Ordering::Relaxed);
        self.write_idx.store(write.wrapping_add(1), Ordering::Release);
        true
    }

    #[inline(always)]
    pub fn pop(&self) -> Option<NoteEvent> {
        let read = self.read_idx.load(Ordering::Relaxed);
        let write = self.write_idx.load(Ordering::Acquire);
        if read == write {
            return None;
        }
        let raw = self.slots[read & MIDI_QUEUE_MASK].load(Ordering::Relaxed);
        self.read_idx.store(read.wrapping_add(1), Ordering::Release);
        unpack_event(raw)
    }
}

impl Default for MidiEventQueue {
    fn default() -> Self {
        Self::new()
    }
}

const TAG_NOTE_ON: u64 = 1;
const TAG_NOTE_OFF: u64 = 2;
const TAG_ALL_NOTES_OFF: u64 = 3;
const TAG_PITCH_BEND: u64 = 4;
const TAG_MOD_WHEEL: u64 = 5;
const TAG_BREATH: u64 = 6;
const TAG_AFTERTOUCH: u64 = 7;

#[inline(always)]
fn pack_event(event: NoteEvent) -> u64 {
    match event {
        NoteEvent::NoteOn { note, velocity } => {
            (TAG_NOTE_ON << 56)
                | ((note as u64) << 48)
                | (velocity.clamp(0.0, 1.0).to_bits() as u64)
        }
        NoteEvent::NoteOff { note } => (TAG_NOTE_OFF << 56) | ((note as u64) << 48),
        NoteEvent::AllNotesOff => TAG_ALL_NOTES_OFF << 56,
        NoteEvent::PitchBend { value } => {
            (TAG_PITCH_BEND << 56) | (value.clamp(-1.0, 1.0).to_bits() as u64)
        }
        NoteEvent::ModWheel { value } => {
            (TAG_MOD_WHEEL << 56) | (value.clamp(0.0, 1.0).to_bits() as u64)
        }
        NoteEvent::Breath { value } => {
            (TAG_BREATH << 56) | (value.clamp(0.0, 1.0).to_bits() as u64)
        }
        NoteEvent::Aftertouch { value } => {
            (TAG_AFTERTOUCH << 56) | (value.clamp(0.0, 1.0).to_bits() as u64)
        }
    }
}

#[inline(always)]
fn unpack_event(raw: u64) -> Option<NoteEvent> {
    let tag = raw >> 56;
    let note = ((raw >> 48) & 0x7F) as u8;
    let val = f32::from_bits(raw as u32);
    match tag {
        TAG_NOTE_ON => Some(NoteEvent::NoteOn {
            note,
            velocity: if val.is_finite() {
                val.clamp(0.0, 1.0)
            } else {
                0.8
            },
        }),
        TAG_NOTE_OFF => Some(NoteEvent::NoteOff { note }),
        TAG_ALL_NOTES_OFF => Some(NoteEvent::AllNotesOff),
        TAG_PITCH_BEND => Some(NoteEvent::PitchBend {
            value: if val.is_finite() {
                val.clamp(-1.0, 1.0)
            } else {
                0.0
            },
        }),
        TAG_MOD_WHEEL => Some(NoteEvent::ModWheel {
            value: if val.is_finite() {
                val.clamp(0.0, 1.0)
            } else {
                0.0
            },
        }),
        TAG_BREATH => Some(NoteEvent::Breath {
            value: if val.is_finite() {
                val.clamp(0.0, 1.0)
            } else {
                1.0
            },
        }),
        TAG_AFTERTOUCH => Some(NoteEvent::Aftertouch {
            value: if val.is_finite() {
                val.clamp(0.0, 1.0)
            } else {
                0.0
            },
        }),
        _ => None,
    }
}

/// Parses a single MIDI channel-voice message into a [`NoteEvent`].
pub fn parse_midi_message(msg: &[u8]) -> Option<NoteEvent> {
    let status = *msg.first()? & 0xF0;
    match status {
        0x90 if msg.len() >= 3 => {
            let note = msg[1] & 0x7F;
            let vel = msg[2] & 0x7F;
            if vel == 0 {
                Some(NoteEvent::NoteOff { note })
            } else {
                Some(NoteEvent::NoteOn {
                    note,
                    velocity: vel as f32 / 127.0,
                })
            }
        }
        0x80 if msg.len() >= 2 => {
            let note = msg[1] & 0x7F;
            Some(NoteEvent::NoteOff { note })
        }
        0xE0 if msg.len() >= 3 => {
            let lsb = (msg[1] & 0x7F) as i32;
            let msb = (msg[2] & 0x7F) as i32;
            let raw = (msb << 7) | lsb;
            let norm = (raw - 8192) as f32 / 8192.0;
            Some(NoteEvent::PitchBend {
                value: norm.clamp(-1.0, 1.0),
            })
        }
        0xB0 if msg.len() >= 3 => {
            let cc = msg[1] & 0x7F;
            let val = (msg[2] & 0x7F) as f32 / 127.0;
            match cc {
                1 => Some(NoteEvent::ModWheel { value: val }),
                2 | 11 => Some(NoteEvent::Breath { value: val }),
                120 | 123 => Some(NoteEvent::AllNotesOff),
                _ => None,
            }
        }
        0xD0 if msg.len() >= 2 => {
            let pressure = (msg[1] & 0x7F) as f32 / 127.0;
            Some(NoteEvent::Aftertouch { value: pressure })
        }
        _ => None,
    }
}

/// Keeps all connected MIDI input ports alive for the duration of the app.
pub struct MidiHandle {
    _connections: Vec<MidiInputConnection<()>>,
    /// Per-port lock-free queues drained directly by the audio thread.
    pub queues: Vec<Arc<MidiEventQueue>>,
}

impl MidiHandle {
    /// Connects to every available MIDI input port, failing gracefully when no hardware
    /// or permissions are present.
    pub fn connect_all() -> Self {
        let mut connections = Vec::new();
        let mut queues = Vec::new();

        let probe = match MidiInput::new("kazooyah-probe") {
            Ok(mut input) => {
                input.ignore(Ignore::Sysex | Ignore::Time | Ignore::ActiveSense);
                input
            }
            Err(err) => {
                eprintln!("kazooyah: MIDI unavailable ({err}); continuing without MIDI input");
                return Self {
                    _connections: connections,
                    queues,
                };
            }
        };

        let ports = probe.ports();
        if ports.is_empty() {
            return Self {
                _connections: connections,
                queues,
            };
        }

        for (index, port) in ports.into_iter().take(MAX_MIDI_PORTS).enumerate() {
            let name = probe
                .port_name(&port)
                .unwrap_or_else(|_| format!("Port {}", index + 1));
            let mut client = match MidiInput::new(&format!("kazooyah-in-{index}")) {
                Ok(c) => c,
                Err(err) => {
                    eprintln!("kazooyah: skipping MIDI port '{name}': {err}");
                    continue;
                }
            };
            client.ignore(Ignore::Sysex | Ignore::Time | Ignore::ActiveSense);

            let queue = Arc::new(MidiEventQueue::new());
            let producer = Arc::clone(&queue);
            match client.connect(
                &port,
                &format!("kazooyah-{index}"),
                move |_stamp, message, _| {
                    if let Some(ev) = parse_midi_message(message) {
                        let _ = producer.push(ev);
                    }
                },
                (),
            ) {
                Ok(conn) => {
                    eprintln!("kazooyah: connected MIDI input '{name}'");
                    connections.push(conn);
                    queues.push(queue);
                }
                Err(err) => {
                    eprintln!("kazooyah: could not connect MIDI port '{name}': {err}");
                }
            }
        }

        Self {
            _connections: connections,
            queues,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_core_midi_messages() {
        assert_eq!(
            parse_midi_message(&[0x90, 60, 127]),
            Some(NoteEvent::NoteOn {
                note: 60,
                velocity: 1.0
            })
        );
        assert_eq!(
            parse_midi_message(&[0x90, 60, 0]),
            Some(NoteEvent::NoteOff { note: 60 })
        );
        assert_eq!(
            parse_midi_message(&[0x80, 64, 64]),
            Some(NoteEvent::NoteOff { note: 64 })
        );
        assert_eq!(
            parse_midi_message(&[0xB0, 1, 127]),
            Some(NoteEvent::ModWheel { value: 1.0 })
        );
        assert_eq!(
            parse_midi_message(&[0xB0, 2, 0]),
            Some(NoteEvent::Breath { value: 0.0 })
        );
        assert_eq!(
            parse_midi_message(&[0xB0, 123, 0]),
            Some(NoteEvent::AllNotesOff)
        );
        assert_eq!(
            parse_midi_message(&[0xD0, 127]),
            Some(NoteEvent::Aftertouch { value: 1.0 })
        );
        assert_eq!(
            parse_midi_message(&[0xE0, 0, 64]),
            Some(NoteEvent::PitchBend { value: 0.0 })
        );
    }

    #[test]
    fn queue_round_trips_events() {
        let q = MidiEventQueue::new();
        assert!(q.push(NoteEvent::NoteOn {
            note: 69,
            velocity: 0.75
        }));
        assert!(q.push(NoteEvent::AllNotesOff));
        assert_eq!(
            q.pop(),
            Some(NoteEvent::NoteOn {
                note: 69,
                velocity: 0.75
            })
        );
        assert_eq!(q.pop(), Some(NoteEvent::AllNotesOff));
        assert_eq!(q.pop(), None);
    }
}
