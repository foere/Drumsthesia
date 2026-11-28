//! Beats, bars, tempo and time signatures of a song.

use std::time::Duration;

use midly::{MetaMessage, TrackEvent, TrackEventKind};

use crate::{pulses_to_duration, TempoTrack};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beat {
    pub time: Duration,
    /// First beat of a bar.
    pub is_bar_start: bool,
    /// 1-based bar number.
    pub bar: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub time: Duration,
    pub numerator: u8,
    pub denominator: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoChange {
    pub time: Duration,
    pub bpm: f32,
}

#[derive(Debug, Clone, Default)]
pub struct BeatGrid {
    pub beats: Vec<Beat>,
    pub time_signatures: Vec<TimeSignature>,
    pub tempos: Vec<TempoChange>,
}

/// Compound meters (6/8, 9/8, 12/8...) are felt in dotted-quarter beats.
pub fn is_compound(numerator: u8, denominator: u8) -> bool {
    denominator == 8 && numerator > 3 && numerator % 3 == 0
}

/// (beats per bar, pulses per beat) for a time signature.
fn beat_unit(num: u8, den: u8, ppq: u64) -> (u32, u64) {
    let note = ppq * 4 / den as u64;
    if is_compound(num, den) {
        (num as u32 / 3, note * 3)
    } else {
        (num as u32, note)
    }
}

impl BeatGrid {
    pub fn build(
        tracks: &[Vec<TrackEvent>],
        tempo_track: &TempoTrack,
        pulses_per_quarter_note: u16,
    ) -> Self {
        let ppq = pulses_per_quarter_note as u64;
        let to_time = |pulses: u64| pulses_to_duration(tempo_track, pulses, pulses_per_quarter_note);

        // (pulses, numerator, denominator)
        let mut signatures: Vec<(u64, u8, u8)> = Vec::new();
        let mut end_pulses = 0u64;
        for events in tracks {
            let mut pulses = 0u64;
            for event in events {
                pulses += event.delta.as_int() as u64;
                if let TrackEventKind::Meta(MetaMessage::TimeSignature(num, den_pow, _, _)) =
                    event.kind
                {
                    if num > 0 && den_pow < 7 {
                        signatures.push((pulses, num, 1 << den_pow));
                    }
                }
            }
            end_pulses = end_pulses.max(pulses);
        }
        signatures.sort_by_key(|s| s.0);
        signatures.dedup_by_key(|s| s.0);
        if signatures.first().map_or(true, |s| s.0 > 0) {
            signatures.insert(0, (0, 4, 4));
        }

        let mut beats = Vec::new();
        let mut pulses = 0u64;
        let mut beat_in_bar = 0u32;
        let mut bar = 0u32;
        let mut sig_index = 0;
        while pulses <= end_pulses {
            // A time signature change always starts a new bar.
            while sig_index + 1 < signatures.len() && signatures[sig_index + 1].0 <= pulses {
                sig_index += 1;
                beat_in_bar = 0;
            }
            let (_, num, den) = signatures[sig_index];
            let (beats_per_bar, beat_pulses) = beat_unit(num, den, ppq);
            if beat_in_bar == 0 {
                bar += 1;
            }
            beats.push(Beat {
                time: to_time(pulses),
                is_bar_start: beat_in_bar == 0,
                bar,
            });
            beat_in_bar = (beat_in_bar + 1) % beats_per_bar;
            pulses += beat_pulses.max(1);
        }

        let time_signatures = signatures
            .iter()
            .map(|&(p, numerator, denominator)| TimeSignature {
                time: to_time(p),
                numerator,
                denominator,
            })
            .collect();

        let mut tempos: Vec<TempoChange> = tempo_track
            .iter()
            .map(|e| TempoChange {
                time: to_time(e.absolute_pulses),
                bpm: 60_000_000.0 / e.tempo as f32,
            })
            .collect();
        if tempos.first().map_or(true, |t| t.time > Duration::ZERO) {
            // MIDI default tempo is 120bpm.
            tempos.insert(
                0,
                TempoChange {
                    time: Duration::ZERO,
                    bpm: 120.0,
                },
            );
        }

        Self {
            beats,
            time_signatures,
            tempos,
        }
    }

    pub fn tempo_at(&self, time: Duration) -> f32 {
        self.tempos
            .iter()
            .rev()
            .find(|t| t.time <= time)
            .or(self.tempos.first())
            .map_or(120.0, |t| t.bpm)
    }

    pub fn time_signature_at(&self, time: Duration) -> (u8, u8) {
        self.time_signatures
            .iter()
            .rev()
            .find(|t| t.time <= time)
            .or(self.time_signatures.first())
            .map_or((4, 4), |t| (t.numerator, t.denominator))
    }

    /// Length of one beat at the start of the song.
    pub fn first_beat_duration(&self) -> Duration {
        match self.beats.get(1) {
            Some(b) => b.time - self.beats[0].time,
            None => Duration::from_millis(500),
        }
    }

    /// Beats per bar at the start of the song.
    pub fn first_bar_beats(&self) -> u8 {
        let (num, den) = self.time_signature_at(Duration::ZERO);
        if is_compound(num, den) {
            num / 3
        } else {
            num
        }
    }

    /// Tempo in the beat unit musicians would count at `time`: quarter
    /// notes normally, dotted quarters in compound meters like 12/8.
    pub fn beat_bpm_at(&self, time: Duration) -> f32 {
        let (num, den) = self.time_signature_at(time);
        let quarter_bpm = self.tempo_at(time);
        if is_compound(num, den) {
            quarter_bpm * 2.0 / 3.0
        } else {
            quarter_bpm * den as f32 / 4.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use midly::num::{u24, u28};

    fn ev(delta: u32, kind: TrackEventKind<'static>) -> TrackEvent<'static> {
        TrackEvent {
            delta: u28::new(delta),
            kind,
        }
    }

    #[test]
    fn three_four_then_four_four() {
        let ppq = 480u16;
        // 120bpm, 3/4 for two bars, then 4/4 for one bar.
        let track = vec![
            ev(0, TrackEventKind::Meta(MetaMessage::Tempo(u24::new(500_000)))),
            ev(0, TrackEventKind::Meta(MetaMessage::TimeSignature(3, 2, 24, 8))),
            ev(480 * 6, TrackEventKind::Meta(MetaMessage::TimeSignature(4, 2, 24, 8))),
            ev(480 * 4, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
        ];
        let tracks = vec![track];
        let tempo = TempoTrack::build(&tracks);
        let grid = BeatGrid::build(&tracks, &tempo, ppq);

        let bar_starts: Vec<usize> = grid
            .beats
            .iter()
            .enumerate()
            .filter(|(_, b)| b.is_bar_start)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(bar_starts, vec![0, 3, 6, 10]);
        assert_eq!(grid.time_signature_at(Duration::from_secs(1)), (3, 4));
        assert_eq!(grid.time_signature_at(Duration::from_secs(4)), (4, 4));
        assert!((grid.tempo_at(Duration::ZERO) - 120.0).abs() < 0.01);
        assert_eq!(grid.first_bar_beats(), 3);
        assert_eq!(grid.first_beat_duration(), Duration::from_millis(500));
    }

    #[test]
    fn compound_meter_counts_dotted_quarters() {
        // 12/8 at quarter = 90 (dotted quarter = 60), two bars.
        let track = vec![
            ev(0, TrackEventKind::Meta(MetaMessage::Tempo(u24::new(666_667)))),
            ev(0, TrackEventKind::Meta(MetaMessage::TimeSignature(12, 3, 36, 8))),
            ev(240 * 24, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
        ];
        let tracks = vec![track];
        let tempo = TempoTrack::build(&tracks);
        let grid = BeatGrid::build(&tracks, &tempo, 480);
        assert_eq!(grid.first_bar_beats(), 4);
        assert!(grid.beats[4].is_bar_start && !grid.beats[3].is_bar_start);
        let beat = grid.first_beat_duration().as_secs_f32();
        assert!((beat - 1.0).abs() < 0.001, "dotted quarter at 60bpm = 1s, got {beat}");
        assert!((grid.beat_bpm_at(Duration::ZERO) - 60.0).abs() < 0.1);
    }

    #[test]
    fn defaults_without_meta_events() {
        let tracks = vec![vec![ev(480 * 8, TrackEventKind::Meta(MetaMessage::EndOfTrack))]];
        let tempo = TempoTrack::build(&tracks);
        let grid = BeatGrid::build(&tracks, &tempo, 480);
        assert_eq!(grid.time_signature_at(Duration::ZERO), (4, 4));
        assert!((grid.tempo_at(Duration::ZERO) - 120.0).abs() < 0.01);
        assert!(grid.beats[4].is_bar_start);
    }
}
