//! Lock-free fixed-capacity SPSC queue for UI-triggered audition notes and MIDI controls.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

const QUEUE_CAPACITY: usize = 64;
const QUEUE_MASK: usize = QUEUE_CAPACITY - 1;

/// Musical performance event sent from MIDI input, plugin host, or an on-screen keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoteEvent {
    NoteOn { note: u8, velocity: f32 },
    NoteOff { note: u8 },
    AllNotesOff,
    /// Normalised pitch bend in `[-1.0, 1.0]` (±2 semitones by default).
    PitchBend { value: f32 },
    /// Modulation wheel (CC1) in `[0.0, 1.0]`.
    ModWheel { value: f32 },
    /// Breath / expression controller (CC2 / CC11) in `[0.0, 1.0]`.
    Breath { value: f32 },
    /// Channel aftertouch in `[0.0, 1.0]`.
    Aftertouch { value: f32 },
}

impl NoteEvent {
    const TAG_NOTE_ON: u64 = 1;
    const TAG_NOTE_OFF: u64 = 2;
    const TAG_ALL_NOTES_OFF: u64 = 3;
    const TAG_PITCH_BEND: u64 = 4;
    const TAG_MOD_WHEEL: u64 = 5;
    const TAG_BREATH: u64 = 6;
    const TAG_AFTERTOUCH: u64 = 7;

    #[inline(always)]
    fn pack(self) -> u64 {
        match self {
            Self::NoteOn { note, velocity } => {
                (Self::TAG_NOTE_ON << 56)
                    | ((note as u64) << 48)
                    | (velocity.clamp(0.0, 1.0).to_bits() as u64)
            }
            Self::NoteOff { note } => (Self::TAG_NOTE_OFF << 56) | ((note as u64) << 48),
            Self::AllNotesOff => Self::TAG_ALL_NOTES_OFF << 56,
            Self::PitchBend { value } => {
                (Self::TAG_PITCH_BEND << 56) | (value.clamp(-1.0, 1.0).to_bits() as u64)
            }
            Self::ModWheel { value } => {
                (Self::TAG_MOD_WHEEL << 56) | (value.clamp(0.0, 1.0).to_bits() as u64)
            }
            Self::Breath { value } => {
                (Self::TAG_BREATH << 56) | (value.clamp(0.0, 1.0).to_bits() as u64)
            }
            Self::Aftertouch { value } => {
                (Self::TAG_AFTERTOUCH << 56) | (value.clamp(0.0, 1.0).to_bits() as u64)
            }
        }
    }

    #[inline(always)]
    fn unpack(raw: u64) -> Option<Self> {
        let tag = raw >> 56;
        let note = ((raw >> 48) & 0x7F) as u8;
        let val = f32::from_bits(raw as u32);
        match tag {
            Self::TAG_NOTE_ON => Some(Self::NoteOn {
                note,
                velocity: if val.is_finite() {
                    val.clamp(0.0, 1.0)
                } else {
                    0.8
                },
            }),
            Self::TAG_NOTE_OFF => Some(Self::NoteOff { note }),
            Self::TAG_ALL_NOTES_OFF => Some(Self::AllNotesOff),
            Self::TAG_PITCH_BEND => Some(Self::PitchBend {
                value: if val.is_finite() {
                    val.clamp(-1.0, 1.0)
                } else {
                    0.0
                },
            }),
            Self::TAG_MOD_WHEEL => Some(Self::ModWheel {
                value: if val.is_finite() {
                    val.clamp(0.0, 1.0)
                } else {
                    0.0
                },
            }),
            Self::TAG_BREATH => Some(Self::Breath {
                value: if val.is_finite() {
                    val.clamp(0.0, 1.0)
                } else {
                    1.0
                },
            }),
            Self::TAG_AFTERTOUCH => Some(Self::Aftertouch {
                value: if val.is_finite() {
                    val.clamp(0.0, 1.0)
                } else {
                    0.0
                },
            }),
            _ => None,
        }
    }
}

/// Safe, lock-free, single-producer single-consumer queue for UI-to-audio events.
///
/// The UI thread calls [`Self::push`], and the audio thread drains via [`Self::pop`].
pub struct UiEventQueue {
    write_idx: AtomicUsize,
    read_idx: AtomicUsize,
    slots: [AtomicU64; QUEUE_CAPACITY],
}

impl UiEventQueue {
    pub fn new() -> Self {
        Self {
            write_idx: AtomicUsize::new(0),
            read_idx: AtomicUsize::new(0),
            slots: std::array::from_fn(|_| AtomicU64::new(0)),
        }
    }

    /// Attempts to enqueue an event without blocking. Returns `false` if full.
    #[inline(always)]
    pub fn push(&self, event: NoteEvent) -> bool {
        let write = self.write_idx.load(Ordering::Relaxed);
        let read = self.read_idx.load(Ordering::Acquire);
        if write.wrapping_sub(read) >= QUEUE_CAPACITY {
            return false;
        }
        self.slots[write & QUEUE_MASK].store(event.pack(), Ordering::Relaxed);
        self.write_idx.store(write.wrapping_add(1), Ordering::Release);
        true
    }

    /// Pops the next queued event on the audio thread without blocking or allocating.
    #[inline(always)]
    pub fn pop(&self) -> Option<NoteEvent> {
        let read = self.read_idx.load(Ordering::Relaxed);
        let write = self.write_idx.load(Ordering::Acquire);
        if read == write {
            return None;
        }
        let raw = self.slots[read & QUEUE_MASK].load(Ordering::Relaxed);
        self.read_idx.store(read.wrapping_add(1), Ordering::Release);
        NoteEvent::unpack(raw)
    }

    /// Drops any pending events (typically called from `reset`).
    pub fn clear(&self) {
        let write = self.write_idx.load(Ordering::Acquire);
        self.read_idx.store(write, Ordering::Release);
    }

    pub fn is_empty(&self) -> bool {
        self.read_idx.load(Ordering::Acquire) == self.write_idx.load(Ordering::Acquire)
    }
}

impl Default for UiEventQueue {
    fn default() -> Self {
        Self::new()
    }
}
