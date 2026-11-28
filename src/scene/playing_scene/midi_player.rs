use crate::{target::Target, OutputManager};
use midly::MidiMessage;
use std::{cell::RefCell, collections::HashSet, rc::Rc, time::Duration};
use winit::{
    dpi::PhysicalPosition,
    event::{ElementState, MouseButton},
};

use crate::utils::keys::KeyboardInput;

mod rewind_controler;
use rewind_controler::RewindController;

use super::midi_mapping::get_midi_mapping_for_note;

pub struct MidiPlayer {
    playback: lib_midi::PlaybackState,
    rewind_controller: RewindController,
    pub output_manager: Rc<RefCell<OutputManager>>,
    midi_file: Rc<lib_midi::Midi>,
    wait_for_notes: WaitForNotes,
    guide_notes: bool,
    drums_volume: u8,
    music_volume: u8,
    metronome_volume: u8,
    count_in: Option<CountIn>,
}

/// One bar of clicks during the lead-in, ending at song time 0.
#[derive(Clone, Copy)]
pub struct CountIn {
    pub beats: u8,
    /// Beat length in song seconds.
    pub beat: f32,
}

impl CountIn {
    /// Song time of count-in beat `k` (0-based).
    fn beat_time(&self, k: u8) -> f32 {
        -((self.beats - k) as f32) * self.beat
    }

    /// The count-in number (1-based) being shown at song time `t`, if any.
    pub fn number_at(&self, t: f32) -> Option<u8> {
        (0..self.beats)
            .rev()
            .find(|&k| t >= self.beat_time(k))
            .filter(|_| t < 0.0)
            .map(|k| k + 1)
    }
}

impl MidiPlayer {
    pub fn new(target: &mut Target) -> Self {
        let midi_file = target.midi_file.as_ref().unwrap();

        let count_in = target.config.count_in.then(|| CountIn {
            beats: midi_file.grid.first_bar_beats(),
            beat: midi_file.grid.first_beat_duration().as_secs_f32(),
        });
        // Make the lead-in long enough for a full count-in bar plus a moment to get ready.
        let lead_in = count_in
            .map(|c| c.beats as f32 * c.beat + 1.0)
            .unwrap_or(0.0)
            .max(4.0);

        let mut player = Self {
            playback: lib_midi::PlaybackState::new(
                Duration::from_secs_f32(lead_in),
                &midi_file.merged_track,
            ),
            rewind_controller: RewindController::None,
            output_manager: target.output_manager.clone(),
            midi_file: midi_file.clone(),
            wait_for_notes: WaitForNotes::default(),
            guide_notes: target.config.guide_notes,
            drums_volume: target.config.drums_volume,
            music_volume: target.config.music_volume,
            metronome_volume: target.config.metronome_volume,
            count_in,
        };

        player.update(target, Duration::ZERO);

        player
    }

    /// When playing: returns midi events
    ///
    /// When paused: returns None
    pub fn update(
        &mut self,
        target: &mut Target,
        delta: Duration,
    ) -> Option<Vec<lib_midi::MidiEvent>> {
        rewind_controler::update(self, target);

        if delta.is_zero() {
            for channel in 0..16 {
                let value = if channel == 9 {
                    self.drums_volume
                } else if channel == 15 {
                    self.metronome_volume
                } else {
                    self.music_volume
                };
                let msg = MidiMessage::Controller {
                    controller: midly::num::u7::new(7),
                    value: midly::num::u7::new(value),
                };
                target.output_manager.borrow_mut().midi_event(channel, msg)
            }
        }

        let elapsed = (delta / 10) * (target.config.speed_multiplier * 10.0) as u32;

        let before = self.time_without_lead_in();
        let events = self.playback.update(&self.midi_file.merged_track, elapsed);
        self.play_count_in(before, self.time_without_lead_in());

        events.iter().for_each(|event| {
            let is_drum_channel = event.channel == midly::num::u7::new(9);
            let channel = event.channel;

            match event.message {
                MidiMessage::ProgramChange { program: _ } => {
                    self.output_manager
                        .borrow_mut()
                        .midi_event(channel, event.message);
                }
                MidiMessage::PitchBend { bend: _ } => {
                    self.output_manager
                        .borrow_mut()
                        .midi_event(channel, event.message);
                }
                MidiMessage::Controller {
                    controller: _,
                    value: _,
                } => {
                    self.output_manager
                        .borrow_mut()
                        .midi_event(channel, event.message);
                }
                MidiMessage::NoteOn { key, vel: _ } => {
                    if is_drum_channel {
                        self.wait_for_notes
                            .press_key(KeyPressSource::File, key.as_int(), true);
                    }

                    if !self.guide_notes && is_drum_channel && event.track_id != 99 {
                        return;
                    }

                    self.output_manager
                        .borrow_mut()
                        .midi_event(channel, event.message);
                }
                MidiMessage::NoteOff { key, .. } => {
                    if is_drum_channel {
                        self.wait_for_notes
                            .press_key(KeyPressSource::File, key.as_int(), false);
                    }

                    if !self.guide_notes && is_drum_channel && event.track_id != 99 {
                        return;
                    }

                    self.output_manager
                        .borrow_mut()
                        .midi_event(channel, event.message);
                }
                _ => {}
            }
        });

        if self.playback.is_paused() {
            None
        } else {
            Some(events)
        }
    }

    fn play_count_in(&mut self, before: f32, now: f32) {
        use lib_midi::metronome::*;
        let Some(count_in) = self.count_in else { return };
        if now <= before {
            return;
        }
        let mut output = self.output_manager.borrow_mut();
        for k in 0..count_in.beats {
            let t = count_in.beat_time(k);
            if before < t && t <= now {
                let channel = METRONOME_CHANNEL;
                if k == 0 {
                    output.midi_event(
                        channel,
                        MidiMessage::ProgramChange {
                            program: midly::num::u7::new(METRONOME_PROGRAM),
                        },
                    );
                }
                let key = midly::num::u7::new(if k == 0 { ACCENT_KEY } else { REGULAR_KEY });
                output.midi_event(
                    channel,
                    MidiMessage::NoteOn {
                        key,
                        vel: midly::num::u7::new(if k == 0 { 127 } else { 90 }),
                    },
                );
                output.midi_event(
                    channel,
                    MidiMessage::NoteOff {
                        key,
                        vel: midly::num::u7::new(0),
                    },
                );
            }
        }
    }

    pub fn count_in(&self) -> Option<CountIn> {
        self.count_in
    }

    fn clear(&mut self) {
        let mut output = self.output_manager.borrow_mut();
        for note in self.playback.active_notes().iter() {
            output.midi_event(
                note.channel,
                MidiMessage::NoteOff {
                    key: note.key,
                    vel: midly::num::u7::new(0),
                },
            )
        }
    }
}

impl Drop for MidiPlayer {
    fn drop(&mut self) {
        self.clear();
    }
}

impl MidiPlayer {
    pub fn start(&mut self) {
        self.resume();
    }

    pub fn pause_resume(&mut self) {
        if self.playback.is_paused() {
            self.resume();
        } else {
            self.pause();
        }
    }

    pub fn pause(&mut self) {
        self.clear();
        self.playback.pause();
    }

    pub fn resume(&mut self) {
        self.playback.resume();
    }

    fn set_time(&mut self, time: Duration) {
        self.playback.set_time(time);

        let events = self
            .playback
            .update(&self.midi_file.merged_track, Duration::ZERO);
        std::mem::drop(events);

        self.clear();
    }

    pub fn rewind(&mut self, delta: i64) {
        let mut time = self.playback.time();

        if delta < 0 {
            let delta = Duration::from_millis((-delta) as u64);
            time = time.saturating_sub(delta);
        } else {
            let delta = Duration::from_millis(delta as u64);
            time = time.saturating_add(delta);
        }

        self.set_time(time);
    }

    pub fn set_percentage_time(&mut self, p: f32) {
        self.set_time(Duration::from_secs_f32(
            (p * self.playback.lenght().as_secs_f32()).max(0.0),
        ));
    }

    /// Jump to a time on the song clock (the same clock as `time_without_lead_in`).
    pub fn set_song_time(&mut self, secs: f32) {
        let t = (secs + self.playback.leed_in().as_secs_f32()).max(0.0);
        self.set_time(Duration::from_secs_f32(t));
    }

    /// Where a song-clock time falls on the progress bar (0..=1).
    pub fn song_time_to_percentage(&self, secs: f32) -> f32 {
        let t = secs + self.playback.leed_in().as_secs_f32();
        (t / self.playback.lenght().as_secs_f32()).clamp(0.0, 1.0)
    }

    pub fn percentage(&self) -> f32 {
        self.playback.percentage()
    }

    pub fn time_without_lead_in(&self) -> f32 {
        self.playback.time().as_secs_f32() - self.playback.leed_in().as_secs_f32()
    }

    pub fn is_paused(&self) -> bool {
        self.playback.is_paused()
    }
}

impl MidiPlayer {
    pub fn keyboard_input(&mut self, input: &KeyboardInput) {
        rewind_controler::handle_keyboard_input(self, input)
    }

    pub fn mouse_input(&mut self, target: &mut Target, state: &ElementState, button: &MouseButton) {
        rewind_controler::handle_mouse_input(self, target, state, button)
    }

    pub fn handle_cursor_moved(&mut self, target: &mut Target, position: &PhysicalPosition<f64>) {
        rewind_controler::handle_cursor_moved(self, target, position)
    }
}

impl MidiPlayer {
    pub fn wait_for_notes(&mut self) -> &mut WaitForNotes {
        &mut self.wait_for_notes
    }
}

pub enum KeyPressSource {
    File,
    User,
}

#[derive(Default)]
pub struct WaitForNotes {
    required_notes: HashSet<u8>,
    played_notes: HashSet<u8>,
}

impl WaitForNotes {
    fn user_press_key(&mut self, note: u8, active: bool) {
        if let Some(mapping) = get_midi_mapping_for_note(note) {
            if active {
                self.played_notes.insert(mapping.id);
            }
        }
    }

    fn file_press_key(&mut self, note: u8, active: bool) {
        if let Some(mapping) = get_midi_mapping_for_note(note) {
            if active {
                self.required_notes.insert(mapping.id);
            }
        }
    }

    fn check_and_drain(&mut self) {
        if !self.required_notes.is_empty() && self.required_notes.is_subset(&self.played_notes) {
            self.required_notes.drain();
            self.played_notes.drain();
        }
    }

    pub fn press_key(&mut self, src: KeyPressSource, note: u8, active: bool) {
        match src {
            KeyPressSource::User => self.user_press_key(note, active),
            KeyPressSource::File => self.file_press_key(note, active),
        }
    }

    pub fn are_required_keys_pressed(&mut self) -> bool {
        self.check_and_drain();
        self.required_notes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::CountIn;

    #[test]
    fn count_in_numbers() {
        let c = CountIn { beats: 4, beat: 0.5 };
        assert_eq!(c.number_at(-2.5), None);
        assert_eq!(c.number_at(-2.0), Some(1));
        assert_eq!(c.number_at(-1.6), Some(1));
        assert_eq!(c.number_at(-1.5), Some(2));
        assert_eq!(c.number_at(-0.1), Some(4));
        assert_eq!(c.number_at(0.0), None);
    }
}
