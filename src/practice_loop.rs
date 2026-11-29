//! A/B section looping with optional automatic speed-up.
//!
//! Pure logic so it can be unit tested; the playing scene does the actual
//! seeking. Times are on the song clock in seconds.

use crate::scoring::Stats;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoSpeedUp {
    /// Pass accuracy (0..=100) needed to count as a clean pass.
    pub threshold: f32,
    /// How much to add to the speed multiplier after a clean pass.
    pub step: f32,
    /// Never speed up beyond this.
    pub max_speed: f32,
}

impl Default for AutoSpeedUp {
    fn default() -> Self {
        Self {
            threshold: 90.0,
            step: 0.05,
            max_speed: 1.0,
        }
    }
}

/// What happened at the end of a loop pass.
#[derive(Debug, Clone, PartialEq)]
pub struct PassResult {
    pub pass: u32,
    pub accuracy: f32,
    pub clean: bool,
    /// New speed if auto speed-up changed it.
    pub new_speed: Option<f32>,
}

#[derive(Debug, Default)]
pub struct PracticeLoop {
    start: Option<f32>,
    end: Option<f32>,
    pub auto_speed_up: Option<AutoSpeedUp>,
    passes: u32,
    last_pass: Option<PassResult>,
}

impl PracticeLoop {
    pub fn new(auto_speed_up: Option<AutoSpeedUp>) -> Self {
        Self {
            auto_speed_up,
            ..Default::default()
        }
    }

    pub fn set_start(&mut self, time: f32) {
        self.start = Some(time);
        if self.end.map_or(false, |end| end <= time) {
            self.end = None;
        }
        self.reset_passes();
    }

    /// Returns false (and ignores the request) if `time` is before the start.
    pub fn set_end(&mut self, time: f32) -> bool {
        match self.start {
            Some(start) if time > start + 0.1 => {
                self.end = Some(time);
                self.reset_passes();
                true
            }
            None => {
                // No start yet: loop from the beginning of the song.
                self.start = Some(f32::MIN);
                self.end = Some(time);
                self.reset_passes();
                true
            }
            _ => false,
        }
    }

    pub fn clear(&mut self) {
        self.start = None;
        self.end = None;
        self.reset_passes();
    }

    fn reset_passes(&mut self) {
        self.passes = 0;
        self.last_pass = None;
    }

    /// `(start, end)` when both ends are set.
    pub fn range(&self) -> Option<(f32, f32)> {
        Some((self.start?, self.end?))
    }

    pub fn start(&self) -> Option<f32> {
        self.start
    }

    pub fn is_active(&self) -> bool {
        self.range().is_some()
    }

    pub fn passes(&self) -> u32 {
        self.passes
    }

    pub fn last_pass(&self) -> Option<&PassResult> {
        self.last_pass.as_ref()
    }

    /// True once `time` is past the loop end plus `grace` (so the last notes
    /// in the loop get a chance to be judged before we jump back).
    pub fn should_wrap(&self, time: f32, grace: f32) -> bool {
        self.range().map_or(false, |(_, end)| time > end + grace)
    }

    /// Where to jump back to: a little before the loop start so the player
    /// can see the notes coming.
    pub fn restart_time(&self, preroll: f32) -> Option<f32> {
        let (start, _) = self.range()?;
        Some((start - preroll).max(-preroll))
    }

    /// Record a finished pass. `pass_stats` should cover only notes in the loop.
    pub fn complete_pass(&mut self, pass_stats: &Stats, speed: f32) -> PassResult {
        self.passes += 1;
        let accuracy = pass_stats.accuracy();
        let threshold = self.auto_speed_up.map_or(90.0, |a| a.threshold);
        let clean = pass_stats.judged() > 0 && accuracy >= threshold;

        let new_speed = match self.auto_speed_up {
            Some(auto) if clean && speed < auto.max_speed - 0.001 => {
                let s = ((speed + auto.step) * 100.0).round() / 100.0;
                Some(s.min(auto.max_speed))
            }
            _ => None,
        };

        let result = PassResult {
            pass: self.passes,
            accuracy,
            clean,
            new_speed,
        };
        self.last_pass = Some(result.clone());
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(perfect: u32, miss: u32) -> Stats {
        Stats {
            perfect,
            miss,
            total_notes: perfect + miss,
            ..Default::default()
        }
    }

    #[test]
    fn set_range_and_wrap() {
        let mut l = PracticeLoop::default();
        assert!(!l.is_active());
        l.set_start(10.0);
        assert!(!l.is_active());
        assert!(!l.set_end(9.0), "end before start is rejected");
        assert!(l.set_end(14.0));
        assert_eq!(l.range(), Some((10.0, 14.0)));
        assert!(!l.should_wrap(14.05, 0.1));
        assert!(l.should_wrap(14.2, 0.1));
        assert_eq!(l.restart_time(1.5), Some(8.5));
    }

    #[test]
    fn end_without_start_loops_from_beginning() {
        let mut l = PracticeLoop::default();
        assert!(l.set_end(5.0));
        assert!(l.is_active());
        assert!(l.restart_time(1.0).unwrap() < 0.0);
    }

    #[test]
    fn moving_start_past_end_clears_end() {
        let mut l = PracticeLoop::default();
        l.set_start(1.0);
        l.set_end(3.0);
        l.set_start(4.0);
        assert!(!l.is_active());
    }

    #[test]
    fn auto_speed_up_only_on_clean_passes() {
        let mut l = PracticeLoop::new(Some(AutoSpeedUp::default()));
        l.set_start(0.0);
        l.set_end(4.0);

        let r = l.complete_pass(&stats(5, 5), 0.7);
        assert!(!r.clean);
        assert_eq!(r.new_speed, None);

        let r = l.complete_pass(&stats(10, 0), 0.7);
        assert!(r.clean);
        assert_eq!(r.new_speed, Some(0.75));
        assert_eq!(l.passes(), 2);

        // Capped at max speed.
        assert_eq!(l.complete_pass(&stats(10, 0), 0.98).new_speed, Some(1.0));
        assert_eq!(l.complete_pass(&stats(10, 0), 1.0).new_speed, None);
    }

    #[test]
    fn empty_pass_is_not_clean() {
        let mut l = PracticeLoop::new(Some(AutoSpeedUp::default()));
        let r = l.complete_pass(&Stats::default(), 0.5);
        assert!(!r.clean);
        assert_eq!(r.new_speed, None);
    }
}
