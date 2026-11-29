use midly::{num::u7, MidiMessage};

use crate::{BeatGrid, MidiEvent, MidiTrack};

pub const METRONOME_TRACK_ID: usize = 99;
pub const METRONOME_CHANNEL: u8 = 15;
pub const METRONOME_PROGRAM: u8 = 115; // wood block
pub const ACCENT_KEY: u8 = 64;
pub const REGULAR_KEY: u8 = 62;

/// Adds a click on every beat (accented on the first beat of each bar) on
/// channel 15, up to the last event of the song.
pub fn add_metronome(mut merged_track: MidiTrack, grid: &BeatGrid) -> MidiTrack {
    let Some(track_end) = merged_track.events.iter().map(|e| e.timestamp).max() else {
        return merged_track;
    };

    let event = |timestamp, message| MidiEvent {
        channel: METRONOME_CHANNEL,
        delta: 0,
        timestamp,
        message,
        track_id: METRONOME_TRACK_ID,
    };

    let mut events = vec![event(
        std::time::Duration::ZERO,
        MidiMessage::ProgramChange {
            program: u7::new(METRONOME_PROGRAM),
        },
    )];

    for beat in grid.beats.iter().take_while(|b| b.time <= track_end) {
        let (key, vel) = if beat.is_bar_start {
            (ACCENT_KEY, 127)
        } else {
            (REGULAR_KEY, 80)
        };
        events.push(event(
            beat.time,
            MidiMessage::NoteOn {
                key: u7::new(key),
                vel: u7::new(vel),
            },
        ));
        events.push(event(
            beat.time,
            MidiMessage::NoteOff {
                key: u7::new(key),
                vel: u7::new(0),
            },
        ));
    }

    merged_track.events.extend(events);
    merged_track
}
