use crate::{metronome::add_metronome, utils, BeatGrid, MidiTrack};
use midly::{Format, Smf, Timing};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// FNV-1a: a small, stable hash used to identify a song across runs.
fn fnv1a(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ *b as u64).wrapping_mul(0x100000001b3)
    })
}

#[derive(Debug, Clone)]
pub struct Midi {
    pub format: Format,
    pub tracks: Vec<MidiTrack>,
    pub merged_track: MidiTrack,
    pub grid: BeatGrid,
    /// File name without extension, for display.
    pub name: String,
    /// Stable identifier of the file contents (hex), e.g. for best scores.
    pub id: String,
    /// Where the file was loaded from (None for built-in lessons).
    pub path: Option<PathBuf>,
}

impl Midi {
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let path = path.as_ref();
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let data = match fs::read(path) {
            Ok(buff) => buff,
            Err(_) => return Err(String::from("Could Not Open File")),
        };
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut midi = if crate::guitar_pro::is_guitar_pro_extension(&ext) {
            let song = crate::guitar_pro::read_song(&data, &ext)?;
            let name = if song.name.trim().is_empty() {
                name
            } else if song.artist.trim().is_empty() {
                song.name.trim().to_string()
            } else {
                format!("{} - {}", song.artist.trim(), song.name.trim())
            };
            let smf = crate::guitar_pro::song_to_smf(&song);
            let mut midi = Self::from_bytes(name, &smf)?;
            // Identify the song by the original file, not the converted MIDI.
            midi.id = format!("{:016x}", fnv1a(&data));
            midi
        } else {
            Self::from_bytes(name, &data)?
        };
        midi.path = Some(path.to_path_buf());
        Ok(midi)
    }

    /// Parse a MIDI file held in memory, e.g. a built-in lesson.
    pub fn from_bytes(name: impl Into<String>, data: &[u8]) -> Result<Self, String> {
        let name = name.into();

        let smf = match Smf::parse(data) {
            Ok(smf) => smf,
            Err(_) => return Err(String::from("Midi Parsing Error (midly lib)")),
        };

        let u_per_quarter_note: u16 = match smf.header.timing {
            Timing::Metrical(t) => t.as_int(),
            Timing::Timecode(_fps, _u) => {
                return Err(String::from("Midi With Timecode Timing, Not Supported!"));
            }
        };

        if smf.tracks.is_empty() {
            return Err(String::from("Midi File Has No Tracks"));
        }

        let tempo_track = utils::TempoTrack::build(&smf.tracks);

        let tracks: Vec<MidiTrack> = smf
            .tracks
            .iter()
            .enumerate()
            .map(|(id, events)| MidiTrack::new(id, &tempo_track, events, u_per_quarter_note))
            .collect();

        let mut merged_track: MidiTrack = tracks[0].clone();

        for track in tracks.iter().skip(1) {
            for n in track.notes.iter().cloned() {
                merged_track.notes.push(n);
            }
            for e in track.events.iter().cloned() {
                merged_track.events.push(e);
            }
        }

        let grid = BeatGrid::build(&smf.tracks, &tempo_track, u_per_quarter_note);
        let mut merged_track = add_metronome(merged_track, &grid);

        merged_track.notes.sort_by_key(|n| n.start);
        merged_track.events.sort_by_key(|n| n.timestamp);

        // Assign Unique Id
        for (i, note) in merged_track.notes.iter_mut().enumerate() {
            note.id = i;
        }

        Ok(Self {
            format: smf.header.format,
            tracks,
            merged_track,
            grid,
            name,
            id: format!("{:016x}", fnv1a(data)),
            path: None,
        })
    }
}
