//! Guitar Pro import: .gp3 / .gp4 / .gp5 / .gpx (GP6) / .gp (GP7+).
//!
//! The file is parsed with the `guitarpro` crate and rendered to a standard
//! MIDI file, which then goes through the normal MIDI loader, so the grid,
//! metronome and scoring all work unchanged.
//!
//! Handled: tempo (initial and changes), time signatures, repeats with
//! 1st/2nd-time endings (unrolled), dotted notes and tuplets, ties, multiple
//! voices, percussion tracks (channel 10) and pitched tracks (tuning + fret +
//! capo, with the track's instrument). Not handled: bends, slides and other
//! expressive effects (they don't matter for drum practice), swing feel,
//! and tempos above 255 BPM (clamped by the parser).

use std::collections::HashMap;

use guitarpro::{model::legacy::key_signature::Duration as GpDuration, NoteType, Song};

/// Ticks per quarter note of the generated MIDI file.
const TPQ: u32 = 960;
const PERCUSSION_CHANNEL: u8 = 9;
/// Kept free for Drumsthesia's own metronome.
const METRONOME_CHANNEL: u8 = 15;

/// Which Guitar Pro flavour a file is, from its extension.
pub fn is_guitar_pro_extension(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "gp3" | "gp4" | "gp5" | "gpx" | "gp"
    )
}

/// Parse a Guitar Pro file. `ext` is the file extension (without the dot).
pub fn read_song(data: &[u8], ext: &str) -> Result<Song, String> {
    let mut song = Song::default();
    let result = match ext.to_ascii_lowercase().as_str() {
        "gp3" => song.read_gp3(data),
        "gp4" => song.read_gp4(data),
        "gp5" => song.read_gp5(data),
        "gpx" => song.read_gpx(data),
        "gp" => song.read_gp(data),
        other => return Err(format!("Not a Guitar Pro file: .{other}")),
    };
    result.map_err(|e| format!("Could not read Guitar Pro file: {e:?}"))?;
    if song.tracks.is_empty() || song.measure_headers.is_empty() {
        return Err("Guitar Pro file has no tracks".into());
    }
    Ok(song)
}

/// Length of a note value in ticks, including dots and tuplets.
fn duration_ticks(d: &GpDuration) -> u32 {
    let value = u32::from(d.value.max(1));
    let mut ticks = TPQ * 4 / value;
    if d.dotted {
        ticks = ticks * 3 / 2;
    } else if d.double_dotted {
        ticks = ticks * 7 / 4;
    }
    if d.tuplet_enters > 1 && d.tuplet_times > 0 {
        ticks = ticks * u32::from(d.tuplet_times) / u32::from(d.tuplet_enters);
    }
    ticks.max(1)
}

fn measure_ticks(song: &Song, index: usize) -> u32 {
    let ts = &song.measure_headers[index].time_signature;
    let num = ts.numerator.max(1) as u32;
    num * TPQ * 4 / u32::from(ts.denominator.value.max(1))
}

/// Measure indices in playing order, with repeats and endings unrolled.
pub fn play_order(song: &Song) -> Vec<usize> {
    let headers = &song.measure_headers;
    let n = headers.len();
    let mut order = Vec::with_capacity(n);
    let mut remaining: HashMap<usize, i32> = HashMap::new();
    let mut start = 0usize;
    let mut pass = 1u32;
    let mut i = 0usize;

    // Guard against malformed files with endless repeats.
    while i < n && order.len() < n * 16 {
        let h = &headers[i];
        if h.repeat_open && i != start {
            start = i;
            pass = 1;
        }
        // An ending bar plays only on its passes.
        if h.repeat_alternative != 0 && pass <= 8 && h.repeat_alternative & (1 << (pass - 1)) == 0 {
            i += 1;
            continue;
        }
        order.push(i);

        if h.repeat_close >= 0 {
            let left = remaining.entry(i).or_insert(i32::from(h.repeat_close).max(1));
            if *left > 0 {
                *left -= 1;
                i = start;
                pass += 1;
                continue;
            }
            remaining.remove(&i);
            start = i + 1;
        }
        i += 1;
    }
    order
}

/// Absolute-tick MIDI event.
struct Event {
    tick: u32,
    /// Sort key so that note-offs come before note-ons at the same tick.
    order: u8,
    bytes: Vec<u8>,
}

fn vlq(mut n: u32, out: &mut Vec<u8>) {
    let mut buf = [0u8; 5];
    let mut i = 4;
    buf[i] = (n & 0x7f) as u8;
    n >>= 7;
    while n > 0 {
        i -= 1;
        buf[i] = ((n & 0x7f) as u8) | 0x80;
        n >>= 7;
    }
    out.extend_from_slice(&buf[i..]);
}

fn write_track(mut events: Vec<Event>, name: &str) -> Vec<u8> {
    let mut name_bytes = vec![0xff, 0x03];
    vlq(name.len() as u32, &mut name_bytes);
    name_bytes.extend_from_slice(name.as_bytes());
    events.push(Event {
        tick: 0,
        order: 0,
        bytes: name_bytes,
    });
    events.sort_by_key(|e| (e.tick, e.order));

    let mut data = Vec::new();
    let mut now = 0;
    for e in events {
        vlq(e.tick - now, &mut data);
        data.extend_from_slice(&e.bytes);
        now = e.tick;
    }
    data.extend_from_slice(&[0x00, 0xff, 0x2f, 0x00]);

    let mut out = b"MTrk".to_vec();
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&data);
    out
}

fn tempo_event(tick: u32, bpm: f32) -> Event {
    let us = (60_000_000.0 / bpm.max(1.0)).round() as u32;
    Event {
        tick,
        order: 1,
        bytes: vec![0xff, 0x51, 0x03, (us >> 16) as u8, (us >> 8) as u8, us as u8],
    }
}

/// Render a parsed Guitar Pro song as a standard MIDI file (format 1).
pub fn song_to_smf(song: &Song) -> Vec<u8> {
    let order = play_order(song);

    // Start tick of each played bar.
    let mut bar_starts = Vec::with_capacity(order.len());
    let mut tick = 0u32;
    for &m in &order {
        bar_starts.push(tick);
        tick += measure_ticks(song, m);
    }

    // Conductor track: tempo and time signatures.
    let mut conductor = vec![tempo_event(0, f32::from(song.tempo.max(1)))];
    let mut last_sig = None;
    let mut last_header_tempo = 0;
    for (k, &m) in order.iter().enumerate() {
        let h = &song.measure_headers[m];
        let sig = (h.time_signature.numerator.max(1) as u8, h.time_signature.denominator.value.max(1));
        if last_sig != Some(sig) {
            let den_pow = (sig.1 as u32).trailing_zeros() as u8;
            conductor.push(Event {
                tick: bar_starts[k],
                order: 1,
                bytes: vec![0xff, 0x58, 0x04, sig.0, den_pow, 24, 8],
            });
            last_sig = Some(sig);
        }
        // GP6/7 files carry tempo on bar headers.
        if h.tempo > 0 && h.tempo != last_header_tempo {
            if !(k == 0 && h.tempo == i32::from(song.tempo)) {
                conductor.push(tempo_event(bar_starts[k], h.tempo as f32));
            }
            last_header_tempo = h.tempo;
        }
    }

    // Channels: percussion on 10, pitched tracks on the rest (skipping the
    // percussion and metronome channels).
    let mut next_channel = 0u8;
    let mut tracks_out = Vec::new();
    let mut seen_tempo_ticks: Vec<u32> = Vec::new();

    for track in &song.tracks {
        let song_channel = song.channels.get(track.channel_index);
        let percussion = track.percussion_track
            || song_channel.map_or(false, |c| c.channel == PERCUSSION_CHANNEL);
        let channel = if percussion {
            PERCUSSION_CHANNEL
        } else {
            let c = next_channel;
            next_channel += 1;
            while next_channel == PERCUSSION_CHANNEL || next_channel == METRONOME_CHANNEL {
                next_channel += 1;
            }
            next_channel %= 16;
            c
        };

        let mut events = Vec::new();
        if !percussion {
            let program = track
                .midi_program_gpif
                .or(song_channel.map(|c| c.instrument))
                .unwrap_or(25)
                .clamp(0, 127) as u8;
            events.push(Event {
                tick: 0,
                order: 1,
                bytes: vec![0xc0 | channel, program],
            });
        }
        if let Some(c) = song_channel {
            let volume = (c.volume.max(0) as u32 * 127 / 16).min(127) as u8;
            if volume > 0 {
                events.push(Event {
                    tick: 0,
                    order: 1,
                    bytes: vec![0xb0 | channel, 7, volume],
                });
            }
        }

        let tuning: HashMap<i8, i8> = track.strings.iter().copied().collect();
        // (voice, string) -> index of the last note-off, to extend on ties.
        let mut last_off: HashMap<(usize, i8), usize> = HashMap::new();

        for (k, &m) in order.iter().enumerate() {
            let Some(measure) = track.measures.get(m) else { continue };
            for (v, voice) in measure.voices.iter().enumerate() {
                let mut t = bar_starts[k];
                for beat in &voice.beats {
                    let len = duration_ticks(&beat.duration);
                    if let Some(tempo) = beat
                        .effect
                        .mix_table_change
                        .as_ref()
                        .and_then(|mtc| mtc.tempo.as_ref())
                    {
                        if tempo.value > 0 && !seen_tempo_ticks.contains(&t) {
                            seen_tempo_ticks.push(t);
                            conductor.push(tempo_event(t, f32::from(tempo.value)));
                        }
                    }
                    for note in &beat.notes {
                        let pitch = if percussion {
                            // GP7+ drum kits: an explicit MIDI note, or an index into the
                            // kit's articulation table; GP3-5: the "fret" is the MIDI note.
                            note.percussion_midi
                                .map(i32::from)
                                .or_else(|| {
                                    note.percussion_articulation
                                        .and_then(|i| track.drum_articulations.get(i as usize))
                                        .copied()
                                        .filter(|m| *m >= 0)
                                })
                                .unwrap_or(i32::from(note.value))
                        } else {
                            let open = tuning.get(&note.string).copied().unwrap_or(40);
                            i32::from(open) + i32::from(note.value) + track.offset
                        };
                        let pitch = pitch.clamp(0, 127) as u8;
                        match note.kind {
                            NoteType::Rest => continue,
                            NoteType::Tie => {
                                if let Some(&idx) = last_off.get(&(v, note.string)) {
                                    events[idx].tick = t + len * 9 / 10;
                                    continue;
                                }
                            }
                            _ => {}
                        }
                        let velocity = if note.kind == NoteType::Dead {
                            40
                        } else {
                            note.velocity.clamp(1, 127) as u8
                        };
                        let off_tick = if percussion {
                            t + (TPQ / 8).min(len)
                        } else {
                            t + (len * 9 / 10).max(1)
                        };
                        events.push(Event {
                            tick: t,
                            order: 2,
                            bytes: vec![0x90 | channel, pitch, velocity],
                        });
                        events.push(Event {
                            tick: off_tick,
                            order: 0,
                            bytes: vec![0x80 | channel, pitch, 0],
                        });
                        last_off.insert((v, note.string), events.len() - 1);
                    }
                    t += len;
                }
            }
        }
        tracks_out.push(write_track(events, &track.name));
    }

    let mut out = b"MThd".to_vec();
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&((tracks_out.len() + 1) as u16).to_be_bytes());
    out.extend_from_slice(&(TPQ as u16).to_be_bytes());
    out.extend(write_track(conductor, if song.name.is_empty() { "Song" } else { &song.name }));
    for t in tracks_out {
        out.extend(t);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Midi;
    use std::time::Duration;

    fn fixture() -> std::path::PathBuf {
        // Generated by test-data/make_gp.py (see its docstring for contents).
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("test-data/repeats.gp5")
    }

    #[test]
    fn repeats_and_endings_unroll() {
        let data = std::fs::read(fixture()).unwrap();
        let song = read_song(&data, "gp5").unwrap();
        assert_eq!(play_order(&song), vec![0, 1, 0, 2, 3, 4]);
    }

    #[test]
    fn converts_drums_tempo_and_meter() {
        let midi = Midi::new(fixture()).unwrap();
        assert_eq!(midi.name, "Repeats test");

        let drums: Vec<_> = midi
            .merged_track
            .notes
            .iter()
            .filter(|n| n.channel == 9)
            .collect();
        // 12 + 12 + 12 (bar 1 again) + 4 crashes + 3 + 12 triplets
        assert_eq!(drums.len(), 55);
        assert_eq!(drums.iter().filter(|n| n.note == 42).count(), 36);

        let secs = |d: Duration| d.as_secs_f32();
        let crashes: Vec<f32> = drums.iter().filter(|n| n.note == 49).map(|n| secs(n.start)).collect();
        // Four bars at 120bpm = 8s; the 2nd ending is the 4th bar played.
        assert!((crashes[0] - 6.0).abs() < 0.01, "{crashes:?}");

        // Bar 5 played: tempo 90, 3/4 -> starts at 8s, quarter = 0.667s.
        let snares_after: Vec<f32> = drums
            .iter()
            .filter(|n| n.note == 38 && secs(n.start) > 7.9)
            .map(|n| secs(n.start))
            .collect();
        assert!((snares_after[0] - 8.667).abs() < 0.01, "{snares_after:?}");
        assert!((snares_after[1] - 9.333).abs() < 0.01);

        // Last bar: 4/4 at 90 starting at 10s, eighth-note triplets.
        let triplets: Vec<f32> = drums
            .iter()
            .filter(|n| n.note == 42 && secs(n.start) >= 9.99)
            .map(|n| secs(n.start))
            .collect();
        assert_eq!(triplets.len(), 12);
        assert!((triplets[0] - 10.0).abs() < 0.01);
        assert!((triplets[1] - triplets[0] - 0.2222).abs() < 0.005);

        let grid = &midi.grid;
        assert_eq!(grid.time_signature_at(Duration::from_secs(9)), (3, 4));
        assert_eq!(grid.time_signature_at(Duration::from_secs(11)), (4, 4));
        assert!((grid.tempo_at(Duration::from_secs(9)) - 90.0).abs() < 0.1);
        assert!((grid.tempo_at(Duration::from_secs(1)) - 120.0).abs() < 0.1);
    }

    #[test]
    fn converts_pitched_tracks() {
        let midi = Midi::new(fixture()).unwrap();
        let guitar: Vec<_> = midi
            .merged_track
            .notes
            .iter()
            .filter(|n| n.channel != 9)
            .collect();
        let pitches: Vec<u8> = guitar.iter().map(|n| n.note).collect();
        // Open low E each bar, A string 5th fret (D3 = 50) in the 2nd ending.
        assert_eq!(pitches, vec![40, 40, 40, 50, 40, 40]);
        assert!(guitar.iter().all(|n| n.channel != 15), "metronome channel kept free");
    }

    #[test]
    fn durations() {
        let d = |value, dotted, enters, times| GpDuration {
            value,
            dotted,
            tuplet_enters: enters,
            tuplet_times: times,
            ..Default::default()
        };
        assert_eq!(duration_ticks(&d(4, false, 1, 1)), TPQ);
        assert_eq!(duration_ticks(&d(8, true, 1, 1)), TPQ * 3 / 4);
        assert_eq!(duration_ticks(&d(8, false, 3, 2)), TPQ / 3);
        assert_eq!(duration_ticks(&d(1, false, 1, 1)), TPQ * 4);
    }

    #[test]
    fn rejects_garbage() {
        assert!(read_song(b"not a guitar pro file", "gp5").is_err());
        assert!(read_song(b"", "gp").is_err());
    }
}

#[cfg(test)]
mod format_tests {
    use super::*;

    fn load(ext: &str) -> Song {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("test-data/repeats.{ext}"));
        read_song(&std::fs::read(path).unwrap(), ext).unwrap()
    }

    #[test]
    fn older_formats_convert_the_same() {
        let reference = song_to_smf(&load("gp5"));
        for ext in ["gp4", "gp3"] {
            let song = load(ext);
            assert_eq!(play_order(&song), vec![0, 1, 0, 2, 3, 4], "{ext}");
            let midi = crate::Midi::from_bytes(ext, &song_to_smf(&song)).unwrap();
            let drums = midi.merged_track.notes.iter().filter(|n| n.channel == 9).count();
            assert_eq!(drums, 55, "{ext}");
        }
        assert!(!reference.is_empty());
    }

    #[test]
    fn gp7_round_trip() {
        // GP7+ (.gp) files: write the fixture out as .gp and read it back.
        let bytes = load("gp5").write_gp().expect("write .gp");
        let song = read_song(&bytes, "gp").unwrap();
        let midi = crate::Midi::from_bytes("gp7", &song_to_smf(&song)).unwrap();
        // The upstream .gp writer doesn't keep the percussion flag, so the
        // drum notes come back pitched; this only checks the container path.
        assert_eq!(midi.merged_track.notes.len(), 55 + 6);
    }

    /// Unzip a .gp file's score.gpif.
    fn gpif_xml(gp: &[u8]) -> String {
        use std::io::Read;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(gp)).unwrap();
        let mut xml = String::new();
        zip.by_name("Content/score.gpif")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        xml
    }

    #[test]
    fn gp7_drum_kit_articulations() {
        use guitarpro::{io::gpif::Gpif, SongGpifOps};

        // Rewrite the drum track the way Guitar Pro 7/8 stores it: a drumKit
        // instrument set whose articulations map to MIDI notes, and notes that
        // reference an articulation (their fret is meaningless, so zero it).
        let kit = [42, 36, 38, 49]; // hi-hat, kick, snare, crash
        let mut xml = gpif_xml(&load("gp5").write_gp().unwrap());
        let set = format!(
            "<InstrumentSet><Type>drumKit</Type><Elements>{}</Elements></InstrumentSet>",
            kit.iter()
                .map(|m| format!(
                    "<Element><Articulations><Articulation><OutputMidiNumber>{m}</OutputMidiNumber></Articulation></Articulations></Element>"
                ))
                .collect::<String>()
        );
        let first_track_end = xml.find("</Track>").unwrap();
        xml.insert_str(first_track_end, &set);
        for (i, m) in kit.iter().enumerate() {
            let from = format!("<Property name=\"Fret\"><Fret>{m}</Fret></Property>");
            assert!(xml.contains(&from), "fixture has fret {m}");
            let to = format!("<Property name=\"Fret\"><Fret>0</Fret></Property>@@ART{i}@@");
            xml = xml.replace(&from, &to);
        }
        // Move each marker after its note's </Properties>, as a sibling element.
        while let Some(start) = xml.find("@@ART") {
            let end = start + xml[start..][2..].find("@@").unwrap() + 4;
            let index = xml[start + 5..end - 2].to_string();
            xml.replace_range(start..end, "");
            let close = start + xml[start..].find("</Properties>").unwrap() + "</Properties>".len();
            xml.insert_str(
                close,
                &format!("<InstrumentArticulation>{index}</InstrumentArticulation>"),
            );
        }

        let gpif: Gpif = quick_xml::de::from_str(&xml).expect("valid GPIF");
        let mut song = Song::default();
        song.read_gpif(&gpif);
        assert!(song.tracks[0].percussion_track, "drumKit marks the track as drums");
        assert_eq!(song.tracks[0].drum_articulations, kit.to_vec());

        let midi = crate::Midi::from_bytes("gp7 kit", &song_to_smf(&song)).unwrap();
        let drums: Vec<u8> = midi
            .merged_track
            .notes
            .iter()
            .filter(|n| n.channel == 9)
            .map(|n| n.note)
            .collect();
        assert_eq!(drums.len(), 55);
        assert_eq!(drums.iter().filter(|n| **n == 42).count(), 36);
        assert_eq!(drums.iter().filter(|n| **n == 49).count(), 4);
        assert!(!drums.contains(&0), "articulation used instead of fret");
    }
}
