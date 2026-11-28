//! Timing judgement and scoring for play-along sessions.
//!
//! This module is pure logic (no GPU, no audio) so it can be unit tested.
//! All times are in *song* seconds, i.e. the same clock the note highway uses.
//! Timing windows are specified in *real* seconds and scaled by the playback
//! speed, so slowing a song down does not make it easier to hit "Perfect".

/// Timing windows, in real (wall clock) seconds, measured either side of the note.
#[derive(Debug, Clone, Copy)]
pub struct TimingWindows {
    pub perfect: f32,
    pub good: f32,
    pub ok: f32,
}

impl Default for TimingWindows {
    fn default() -> Self {
        Self {
            perfect: 0.035,
            good: 0.075,
            ok: 0.120,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judgement {
    Perfect,
    Good,
    Ok,
    Miss,
    /// A pad hit that didn't match any expected note.
    Extra,
}

impl Judgement {
    pub fn label(&self) -> &'static str {
        match self {
            Judgement::Perfect => "Perfect",
            Judgement::Good => "Good",
            Judgement::Ok => "OK",
            Judgement::Miss => "Miss",
            Judgement::Extra => "Extra",
        }
    }

    /// RGB colour used for feedback marks and text.
    pub fn color(&self) -> (u8, u8, u8) {
        match self {
            Judgement::Perfect => (80, 220, 100),
            Judgement::Good => (180, 220, 60),
            Judgement::Ok => (240, 180, 40),
            Judgement::Miss | Judgement::Extra => (204, 36, 29),
        }
    }

    fn points(&self) -> u32 {
        match self {
            Judgement::Perfect => 100,
            Judgement::Good => 70,
            Judgement::Ok => 40,
            Judgement::Miss | Judgement::Extra => 0,
        }
    }
}

/// Result of a single pad hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitResult {
    pub judgement: Judgement,
    /// Real-time offset from the target note in seconds. Negative = early.
    /// `None` for `Extra` hits.
    pub offset: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum NoteState {
    Pending,
    Hit { judgement: Judgement, offset: f32 },
    Missed,
    /// Jumped over by seeking; not counted either way.
    Skipped,
}

#[derive(Debug, Clone)]
struct ExpectedNote {
    time: f32,
    lane: u8,
    state: NoteState,
}

/// Aggregate statistics for the current run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub perfect: u32,
    pub good: u32,
    pub ok: u32,
    pub miss: u32,
    pub extra: u32,
    pub total_notes: u32,
    pub combo: u32,
    pub max_combo: u32,
    pub score: u32,
    /// Mean real-time offset of all hits in seconds. Negative = rushing.
    pub mean_offset: Option<f32>,
}

impl Stats {
    pub fn judged(&self) -> u32 {
        self.perfect + self.good + self.ok + self.miss
    }

    /// Accuracy in the range 0..=100, over notes judged so far.
    /// Extra hits count against accuracy so pad-mashing isn't rewarded.
    pub fn accuracy(&self) -> f32 {
        let max = (self.judged() + self.extra) as f32 * Judgement::Perfect.points() as f32;
        if max == 0.0 {
            return 100.0;
        }
        let got = self.perfect * Judgement::Perfect.points()
            + self.good * Judgement::Good.points()
            + self.ok * Judgement::Ok.points();
        got as f32 / max * 100.0
    }

    /// Short human readable hint about timing tendency, if notable.
    pub fn tendency(&self) -> Option<String> {
        let offset = self.mean_offset?;
        let ms = (offset * 1000.0).round() as i32;
        if ms <= -10 {
            Some(format!("You're rushing by ~{}ms", -ms))
        } else if ms >= 10 {
            Some(format!("You're dragging by ~{}ms", ms))
        } else {
            Some("Your timing is centred".to_string())
        }
    }
}

pub struct Scorer {
    notes: Vec<ExpectedNote>,
    windows: TimingWindows,
    /// Index of the first note that may still be pending (optimisation).
    cursor: usize,
    extra: u32,
    combo: u32,
    max_combo: u32,
}

impl Scorer {
    /// `notes` is a list of `(song_time_seconds, lane_id)`.
    pub fn new(notes: impl IntoIterator<Item = (f32, u8)>, windows: TimingWindows) -> Self {
        let mut notes: Vec<ExpectedNote> = notes
            .into_iter()
            .map(|(time, lane)| ExpectedNote {
                time,
                lane,
                state: NoteState::Pending,
            })
            .collect();
        notes.sort_by(|a, b| a.time.total_cmp(&b.time));
        // Collapse exact duplicates (same lane, same time) e.g. a flam written as
        // two identical notes after mapping; they can only be hit once.
        notes.dedup_by(|a, b| a.lane == b.lane && (a.time - b.time).abs() < 0.001);

        Self {
            notes,
            windows,
            cursor: 0,
            extra: 0,
            combo: 0,
            max_combo: 0,
        }
    }

    pub fn windows(&self) -> TimingWindows {
        self.windows
    }

    /// Register a pad hit on `lane` at song time `time`.
    pub fn hit(&mut self, time: f32, lane: u8, speed: f32) -> HitResult {
        let speed = speed.max(0.05);
        let ok_window = self.windows.ok * speed;

        // Find the closest pending note in this lane within the OK window.
        let mut best: Option<(usize, f32)> = None;
        for (i, note) in self.notes.iter().enumerate().skip(self.cursor) {
            if note.time - time > ok_window {
                break;
            }
            if note.lane != lane || note.state != NoteState::Pending {
                continue;
            }
            let diff = time - note.time;
            if diff.abs() <= ok_window && best.map_or(true, |(_, d)| diff.abs() < d.abs()) {
                best = Some((i, diff));
            }
        }

        match best {
            Some((i, diff)) => {
                let real_offset = diff / speed;
                let abs = real_offset.abs();
                let judgement = if abs <= self.windows.perfect {
                    Judgement::Perfect
                } else if abs <= self.windows.good {
                    Judgement::Good
                } else {
                    Judgement::Ok
                };
                self.notes[i].state = NoteState::Hit {
                    judgement,
                    offset: real_offset,
                };
                self.combo += 1;
                self.max_combo = self.max_combo.max(self.combo);
                HitResult {
                    judgement,
                    offset: Some(real_offset),
                }
            }
            None => {
                self.extra += 1;
                self.combo = 0;
                HitResult {
                    judgement: Judgement::Extra,
                    offset: None,
                }
            }
        }
    }

    /// Advance the clock: any pending note whose window has fully passed is a miss.
    /// Returns the number of new misses.
    pub fn advance(&mut self, time: f32, speed: f32) -> u32 {
        let ok_window = self.windows.ok * speed.max(0.05);
        let mut misses = 0;
        while let Some(note) = self.notes.get_mut(self.cursor) {
            if time - note.time <= ok_window {
                break;
            }
            if note.state == NoteState::Pending {
                note.state = NoteState::Missed;
                misses += 1;
            }
            self.cursor += 1;
        }
        if misses > 0 {
            self.combo = 0;
        }
        misses
    }

    /// Call after the user rewinds / jumps. Notes before `time` that were never
    /// judged are skipped; notes from `time` onward become playable again.
    pub fn seek(&mut self, time: f32) {
        for note in self.notes.iter_mut() {
            if note.time >= time {
                note.state = NoteState::Pending;
            } else if note.state == NoteState::Pending {
                note.state = NoteState::Skipped;
            }
        }
        self.cursor = self
            .notes
            .iter()
            .position(|n| n.time >= time)
            .unwrap_or(self.notes.len());
        self.combo = 0;
    }

    /// Clear all progress (e.g. restart the song).
    pub fn reset(&mut self) {
        for note in self.notes.iter_mut() {
            note.state = NoteState::Pending;
        }
        self.cursor = 0;
        self.extra = 0;
        self.combo = 0;
        self.max_combo = 0;
    }

    /// True if any notes were jumped over by seeking forward, i.e. this
    /// wasn't a complete run of the song.
    pub fn skipped_any(&self) -> bool {
        self.notes.iter().any(|n| n.state == NoteState::Skipped)
    }

    pub fn stats(&self) -> Stats {
        self.stats_for(|_| true, self.extra)
    }

    /// Stats for notes with `start <= time <= end` only (e.g. one loop pass).
    /// Extra hits aren't tracked by time, so they're excluded here.
    pub fn stats_between(&self, start: f32, end: f32) -> Stats {
        self.stats_for(|t| t >= start && t <= end, 0)
    }

    fn stats_for(&self, include: impl Fn(f32) -> bool, extra: u32) -> Stats {
        let mut stats = Stats {
            extra,
            combo: self.combo,
            max_combo: self.max_combo,
            ..Default::default()
        };
        let mut offset_sum = 0.0;
        let mut hits = 0u32;
        for note in self.notes.iter().filter(|n| include(n.time)) {
            match note.state {
                NoteState::Skipped => continue,
                NoteState::Pending => {}
                NoteState::Missed => stats.miss += 1,
                NoteState::Hit { judgement, offset } => {
                    match judgement {
                        Judgement::Perfect => stats.perfect += 1,
                        Judgement::Good => stats.good += 1,
                        _ => stats.ok += 1,
                    }
                    stats.score += judgement.points();
                    offset_sum += offset;
                    hits += 1;
                }
            }
            stats.total_notes += 1;
        }
        if hits > 0 {
            stats.mean_offset = Some(offset_sum / hits as f32);
        }
        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scorer() -> Scorer {
        // Snare (9) on beats, kick (11) on 1 and 3.
        Scorer::new(
            vec![(1.0, 11), (1.0, 9), (1.5, 9), (2.0, 11), (2.0, 9)],
            TimingWindows::default(),
        )
    }

    #[test]
    fn judges_by_offset() {
        let mut s = scorer();
        assert_eq!(s.hit(1.01, 9, 1.0).judgement, Judgement::Perfect);
        assert_eq!(s.hit(1.45, 9, 1.0).judgement, Judgement::Good);
        assert_eq!(s.hit(2.1, 9, 1.0).judgement, Judgement::Ok);
        let r = s.hit(0.99, 11, 1.0);
        assert_eq!(r.judgement, Judgement::Perfect);
        assert!(r.offset.unwrap() < 0.0, "early hit has negative offset");
    }

    #[test]
    fn wrong_lane_or_far_off_is_extra() {
        let mut s = scorer();
        assert_eq!(s.hit(1.0, 4, 1.0).judgement, Judgement::Extra);
        assert_eq!(s.hit(1.3, 9, 1.0).judgement, Judgement::Extra);
        assert_eq!(s.stats().extra, 2);
    }

    #[test]
    fn a_note_can_only_be_hit_once() {
        let mut s = scorer();
        assert_eq!(s.hit(1.0, 9, 1.0).judgement, Judgement::Perfect);
        assert_eq!(s.hit(1.01, 9, 1.0).judgement, Judgement::Extra);
    }

    #[test]
    fn passing_notes_become_misses_and_break_combo() {
        let mut s = scorer();
        s.hit(1.0, 9, 1.0);
        s.hit(1.0, 11, 1.0);
        assert_eq!(s.stats().combo, 2);
        assert_eq!(s.advance(1.7, 1.0), 1); // snare at 1.5 missed
        let st = s.stats();
        assert_eq!(st.miss, 1);
        assert_eq!(st.combo, 0);
        assert_eq!(st.max_combo, 2);
    }

    #[test]
    fn windows_scale_with_speed() {
        // At half speed song time runs slower, so 0.03s of song time is 0.06s
        // of real time -> Good, not Perfect.
        let mut s = scorer();
        assert_eq!(s.hit(1.03, 9, 0.5).judgement, Judgement::Good);
        // A 0.05s song-time offset at half speed (0.1s real) is OK.
        assert_eq!(s.hit(1.55, 9, 0.5).judgement, Judgement::Ok);
    }

    #[test]
    fn seek_back_replays_and_forward_skips() {
        let mut s = scorer();
        s.hit(1.0, 9, 1.0);
        s.advance(3.0, 1.0);
        assert_eq!(s.stats().miss, 4);

        s.seek(1.4);
        let st = s.stats();
        // Notes at 1.0 keep their result (1 hit, 1 miss); later notes are pending.
        assert_eq!(st.perfect, 1);
        assert_eq!(st.miss, 1);

        let mut s = scorer();
        s.seek(1.9); // jump forward past 1.0 and 1.5
        assert_eq!(s.stats().total_notes, 2);
        s.advance(3.0, 1.0);
        assert_eq!(s.stats().miss, 2);
    }

    #[test]
    fn accuracy_and_tendency() {
        let mut s = scorer();
        for (t, lane) in [(0.97, 11), (0.97, 9), (1.47, 9), (1.97, 11), (1.97, 9)] {
            s.hit(t, lane, 1.0);
        }
        let st = s.stats();
        assert_eq!(st.perfect, 5);
        assert!((st.accuracy() - 100.0).abs() < 0.01);
        assert_eq!(st.tendency().unwrap(), "You're rushing by ~30ms");

        s.hit(2.5, 9, 1.0); // extra hit lowers accuracy
        assert!(s.stats().accuracy() < 100.0);
    }

    #[test]
    fn stats_between_only_counts_range() {
        let mut s = scorer();
        s.hit(1.5, 9, 1.0);
        s.advance(3.0, 1.0);
        let st = s.stats_between(1.4, 1.6);
        assert_eq!(st.total_notes, 1);
        assert_eq!(st.perfect, 1);
        assert_eq!(s.stats_between(1.9, 2.1).miss, 2);
    }

    #[test]
    fn duplicate_notes_collapse() {
        let s = Scorer::new(vec![(1.0, 9), (1.0, 9)], TimingWindows::default());
        assert_eq!(s.stats().total_notes, 1);
    }
}
