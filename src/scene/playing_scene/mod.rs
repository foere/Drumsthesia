use lib_midi::MidiEvent;
use midly::MidiMessage;
use neothesia_pipelines::quad::{QuadInstance, QuadPipeline};
use std::time::{Duration, Instant};
use wgpu_jumpstart::Color;
use winit::{
    dpi::LogicalSize,
    event::{KeyboardInput, WindowEvent},
};

use self::{
    marks::{Marks, PlayedNote},
    midi_mapping::get_midi_mapping_for_note,
};

use super::{Scene, SceneType};
use crate::{
    config::{BestScore, PlayingSceneLayout},
    practice_loop::{AutoSpeedUp, PracticeLoop},
    scoring::{HitResult, Judgement, Scorer, TimingWindows},
    target::Target,
    NeothesiaEvent,
};

mod drum_roll;
mod marks;
use drum_roll::DrumRoll;

mod notes;
use notes::Notes;

mod midi_player;
use midi_player::MidiPlayer;

pub mod midi_mapping;

mod toast_manager;
use toast_manager::ToastManager;

pub struct PlayingScene {
    drum_roll: DrumRoll,
    notes: Notes,
    marks: Marks,
    player: MidiPlayer,
    played_notes: Vec<PlayedNote>,
    quad_pipeline: QuadPipeline,
    toast_manager: ToastManager,
    scorer: Scorer,
    /// Song time seen on the previous frame, used to detect seeks.
    last_time: f32,
    /// Most recent judgement, shown briefly near the hit line.
    last_hit: Option<(HitResult, Instant)>,
    /// When the song reached its end; late hits on the final notes are still
    /// accepted for a short grace period before remaining notes become misses.
    finished_at: Option<Instant>,
    practice_loop: PracticeLoop,
    /// Best score before this run, and whether this run beat it.
    previous_best: Option<BestScore>,
    new_best: bool,
}

/// On-screen control bar actions (mouse-friendly versions of the shortcuts).
#[derive(Clone, Copy, PartialEq)]
enum Control {
    Back,
    Restart,
    PlayPause,
    Slower,
    Faster,
    LoopStart,
    LoopEnd,
    LoopClear,
}

struct ControlButton {
    label: &'static str,
    /// x, y, w, h in logical pixels
    rect: [f32; 4],
    action: Control,
}

const CONTROL_H: f32 = 34.0;

/// Format song-clock seconds as m:ss.s
fn fmt_time(secs: f32) -> String {
    let secs = secs.max(0.0);
    format!("{}:{:04.1}", (secs / 60.0) as u32, secs % 60.0)
}

impl PlayingScene {
    pub fn new(target: &mut Target) -> Self {
        let track_notes = target
            .midi_file
            .as_ref()
            .unwrap()
            .merged_track
            .notes
            .iter()
            .filter(|i| i.channel == 9)
            .map(|i| i.note)
            .collect();

        let drum_roll = DrumRoll::new(
            track_notes,
            &target.gpu,
            &target.transform_uniform,
            target.window_state.logical_size,
            target.config.layout == PlayingSceneLayout::Vertical
        );

        let player = MidiPlayer::new(target);

        let scorer = Scorer::new(
            target
                .midi_file
                .as_ref()
                .unwrap()
                .merged_track
                .notes
                .iter()
                .filter(|n| n.channel == 9)
                .filter_map(|n| {
                    get_midi_mapping_for_note(n.note).map(|m| (n.start.as_secs_f32(), m.id))
                }),
            TimingWindows::default(),
        );
        let last_time = player.time_without_lead_in() + target.config.playback_offset;

        let mut marks = Marks::new(target, drum_roll.lanes());
        marks.update(target, player.time_without_lead_in());

        let mut notes = Notes::new(target, drum_roll.lanes());
        notes.update(target, player.time_without_lead_in());

        Self {
            drum_roll,
            notes,
            marks,
            player,
            played_notes: Default::default(),
            quad_pipeline: QuadPipeline::new(&target.gpu, &target.transform_uniform),
            toast_manager: ToastManager::default(),
            scorer,
            last_time,
            last_hit: None,
            finished_at: None,
            previous_best: target
                .config
                .best_scores
                .get(&target.midi_file.as_ref().unwrap().id)
                .cloned(),
            new_best: false,
            practice_loop: PracticeLoop::new(
                target.config.auto_speed_up.then(AutoSpeedUp::default),
            ),
        }
    }

    /// Jump back to the loop start once a pass is over, judging the pass.
    fn update_loop(&mut self, target: &mut Target) {
        let time = self.song_time(target);
        let speed = target.config.speed_multiplier;
        let grace = self.scorer.windows().ok * speed;

        if !self.practice_loop.should_wrap(time, grace) {
            return;
        }
        let (start, end) = self.practice_loop.range().unwrap();

        // Make sure every note in the loop has been judged.
        self.scorer.advance(end + grace + 0.001, speed);
        let pass = self
            .practice_loop
            .complete_pass(&self.scorer.stats_between(start, end), speed);

        if let Some(new_speed) = pass.new_speed {
            target.config.speed_multiplier = new_speed;
            self.toast_manager
                .toast(format!("Clean pass! Speed up to {:.0}%", new_speed * 100.0));
        }

        let restart = self.practice_loop.restart_time(1.5 * speed).unwrap();
        self.player
            .set_song_time(restart - target.config.playback_offset);
        self.played_notes.retain(|n| n.time < restart);
        self.marks
            .resize(target, self.drum_roll.lanes(), &self.played_notes);
        // update_scoring() sees the backwards jump and re-arms the loop's notes.
    }

    fn loop_keyboard_input(&mut self, target: &mut Target, key: winit::event::VirtualKeyCode) {
        use winit::event::VirtualKeyCode;
        let time = self.song_time(target);
        match key {
            VirtualKeyCode::LBracket => {
                self.practice_loop.set_start(time);
                self.toast_manager
                    .toast(format!("Loop start {} (press ] to set the end)", fmt_time(time)));
            }
            VirtualKeyCode::RBracket => {
                if self.practice_loop.set_end(time) {
                    self.toast_manager.toast(format!("Loop end {}", fmt_time(time)));
                } else {
                    self.toast_manager
                        .toast("Loop end must be after the loop start".to_string());
                }
            }
            VirtualKeyCode::L => {
                self.practice_loop.clear();
                self.toast_manager.toast("Loop cleared".to_string());
            }
            VirtualKeyCode::A => {
                let on = !target.config.auto_speed_up;
                target.config.auto_speed_up = on;
                self.practice_loop.auto_speed_up = on.then(AutoSpeedUp::default);
                self.toast_manager.toast(if on {
                    "Auto speed-up on: +5% after each loop pass at 90%+".to_string()
                } else {
                    "Auto speed-up off".to_string()
                });
            }
            _ => {}
        }
    }

    fn best_for_song(&self, target: &Target) -> Option<BestScore> {
        let id = &target.midi_file.as_ref().unwrap().id;
        target.config.best_scores.get(id).cloned()
    }

    fn scorer_finalized(&self) -> bool {
        let stats = self.scorer.stats();
        stats.judged() == stats.total_notes
    }

    /// Save this run as the song's best if it was a complete run and beat it.
    fn record_best(&mut self, target: &mut Target) {
        let stats = self.scorer.stats();
        if self.practice_loop.is_active() || self.scorer.skipped_any() || stats.judged() == 0 {
            return;
        }
        let midi = target.midi_file.as_ref().unwrap();
        let run = BestScore {
            name: midi.name.clone(),
            accuracy: stats.accuracy(),
            score: stats.score,
            speed: target.config.speed_multiplier,
        };
        if self
            .previous_best
            .as_ref()
            .map_or(true, |best| run.is_better_than(best))
        {
            target.config.best_scores.insert(midi.id.clone(), run);
            self.new_best = true;
        }
    }

    fn control_buttons(&self, target: &Target) -> Vec<ControlButton> {
        let h = target.window_state.logical_size.height;
        let play_label = if self.player.is_paused() { "Play" } else { "Pause" };
        let items: [(&'static str, f32, Control); 8] = [
            ("Back", 64.0, Control::Back),
            ("Restart", 84.0, Control::Restart),
            (play_label, 74.0, Control::PlayPause),
            ("Slower", 74.0, Control::Slower),
            ("Faster", 74.0, Control::Faster),
            ("Loop start", 96.0, Control::LoopStart),
            ("Loop end", 88.0, Control::LoopEnd),
            ("No loop", 80.0, Control::LoopClear),
        ];
        let mut x = 10.0;
        items
            .into_iter()
            .map(|(label, w, action)| {
                let b = ControlButton {
                    label,
                    rect: [x, h - CONTROL_H - 10.0, w, CONTROL_H],
                    action,
                };
                x += w + 6.0;
                b
            })
            .collect()
    }

    fn run_control(&mut self, target: &mut Target, control: Control) {
        use winit::event::VirtualKeyCode;
        match control {
            Control::Back => target.proxy.send_event(NeothesiaEvent::GoBack),
            Control::Restart => self.restart(target),
            Control::PlayPause => self.player.pause_resume(),
            Control::Slower | Control::Faster => {
                let step = if control == Control::Faster { 0.05 } else { -0.05 };
                let speed = ((target.config.speed_multiplier + step) * 100.0).round() / 100.0;
                target.config.speed_multiplier = speed.max(0.1);
                self.toast_manager.speed_toast(target.config.speed_multiplier);
            }
            Control::LoopStart => self.loop_keyboard_input(target, VirtualKeyCode::LBracket),
            Control::LoopEnd => self.loop_keyboard_input(target, VirtualKeyCode::RBracket),
            Control::LoopClear => self.loop_keyboard_input(target, VirtualKeyCode::L),
        }
    }

    /// The control under the mouse cursor, if any.
    fn control_at_cursor(&self, target: &Target) -> Option<Control> {
        let p = &target.window_state.cursor_logical_position;
        self.control_buttons(target)
            .into_iter()
            .find(|b| {
                let [x, y, w, h] = b.rect;
                p.x >= x && p.x <= x + w && p.y >= y && p.y <= y + h
            })
            .map(|b| b.action)
    }

    fn song_time(&self, target: &Target) -> f32 {
        self.player.time_without_lead_in() + target.config.playback_offset
    }

    fn restart(&mut self, target: &mut Target) {
        self.player.set_percentage_time(0.0);
        self.scorer.reset();
        self.played_notes.clear();
        self.last_hit = None;
        self.finished_at = None;
        self.previous_best = self.best_for_song(target);
        self.new_best = false;
        self.last_time = self.song_time(target);
        self.marks
            .resize(target, self.drum_roll.lanes(), &self.played_notes);
        self.player.resume();
    }

    fn update_scoring(&mut self, target: &mut Target) {
        let time = self.song_time(target);
        let jumped = time < self.last_time - 0.001 || time - self.last_time > 0.5;

        if self.player.is_rewinding() || jumped {
            self.scorer.seek(time);
        } else if !self.player.is_paused() {
            let misses = self.scorer.advance(time, target.config.speed_multiplier);
            if misses > 0 {
                self.last_hit = Some((
                    HitResult {
                        judgement: Judgement::Miss,
                        offset: None,
                    },
                    Instant::now(),
                ));
            }
        }

        self.last_time = time;

        if self.player.percentage() >= 1.0 {
            let finished_at = *self.finished_at.get_or_insert_with(Instant::now);
            if finished_at.elapsed() > Duration::from_millis(300) && !self.scorer_finalized() {
                self.scorer.advance(f32::INFINITY, 1.0);
                self.record_best(target);
            }
        } else {
            self.finished_at = None;
        }
    }

    fn queue_hud(&self, target: &mut Target) {
        use wgpu_glyph::{HorizontalAlign, Layout, Section, Text, VerticalAlign};

        let stats = self.scorer.stats();
        let (window_w, window_h) = (
            target.window_state.logical_size.width,
            target.window_state.logical_size.height,
        );
        let white = [1.0, 1.0, 1.0, 1.0];

        // Running score, top right.
        let hud = format!(
            "Score {}   Accuracy {:.1}%   Combo {}",
            stats.score,
            stats.accuracy(),
            stats.combo
        );
        target.text_renderer.queue_text(Section {
            text: vec![Text::new(&hud).with_color(white).with_scale(22.0)],
            screen_position: (window_w - 15.0, 15.0),
            layout: Layout::default_single_line()
                .h_align(HorizontalAlign::Right)
                .v_align(VerticalAlign::Top),
            ..Default::default()
        });

        if let Some((start, end)) = self.practice_loop.range() {
            let mut line = format!(
                "Loop {}–{}   Pass {}",
                if start == f32::MIN { "start".to_string() } else { fmt_time(start) },
                fmt_time(end),
                self.practice_loop.passes() + 1
            );
            if let Some(last) = self.practice_loop.last_pass() {
                line += &format!(
                    "   Last {:.0}%{}",
                    last.accuracy,
                    if last.clean { " (clean)" } else { "" }
                );
            }
            if self.practice_loop.auto_speed_up.is_some() {
                line += &format!("   Auto speed-up ({:.0}%)", target.config.speed_multiplier * 100.0);
            }
            target.text_renderer.queue_text(Section {
                text: vec![Text::new(&line)
                    .with_color([0.95, 0.75, 0.3, 1.0])
                    .with_scale(18.0)],
                screen_position: (window_w - 15.0, 64.0),
                layout: Layout::default_single_line()
                    .h_align(HorizontalAlign::Right)
                    .v_align(VerticalAlign::Top),
                ..Default::default()
            });
        }

        if target.config.wait_for_notes {
            target.text_renderer.queue_text(Section {
                text: vec![Text::new("Wait mode: timing is not strict")
                    .with_color([0.7, 0.7, 0.7, 1.0])
                    .with_scale(16.0)],
                screen_position: (window_w - 15.0, 42.0),
                layout: Layout::default_single_line()
                    .h_align(HorizontalAlign::Right)
                    .v_align(VerticalAlign::Top),
                ..Default::default()
            });
        }

        // Control bar labels.
        for b in self.control_buttons(target) {
            let [x, y, w, h] = b.rect;
            target.text_renderer.queue_text(Section {
                text: vec![Text::new(b.label).with_color(white).with_scale(17.0)],
                screen_position: (x + w / 2.0, y + h / 2.0),
                layout: Layout::default_single_line()
                    .h_align(HorizontalAlign::Center)
                    .v_align(VerticalAlign::Center),
                ..Default::default()
            });
        }

        // Song info, top left (upstream #14).
        {
            let midi = target.midi_file.as_ref().unwrap();
            let now = Duration::from_secs_f32(self.player.time_without_lead_in().max(0.0));
            let bpm = midi.grid.beat_bpm_at(now);
            let (num, den) = midi.grid.time_signature_at(now);
            let speed = target.config.speed_multiplier;
            let tempo = if (speed - 1.0).abs() < 0.001 {
                format!("{:.0} BPM", bpm)
            } else {
                format!("{:.0} BPM at {:.0}% speed = {:.0}", bpm, speed * 100.0, bpm * speed)
            };
            let mut info = format!("{}   ·   {}   ·   {}/{}", midi.name, tempo, num, den);
            if let Some(best) = &self.previous_best {
                info += &format!("   ·   Best {:.0}%", best.accuracy);
            }
            target.text_renderer.queue_text(Section {
                text: vec![Text::new(&info)
                    .with_color([0.8, 0.8, 0.8, 1.0])
                    .with_scale(18.0)],
                screen_position: (15.0, 15.0),
                layout: Layout::default_single_line()
                    .h_align(HorizontalAlign::Left)
                    .v_align(VerticalAlign::Top),
                ..Default::default()
            });
        }

        // Big count-in number (upstream #13).
        if let Some(n) = self
            .player
            .count_in()
            .and_then(|c| c.number_at(self.player.time_without_lead_in()))
        {
            let pos = if target.config.layout == PlayingSceneLayout::Vertical {
                (window_w / 2.0, window_h / 2.0)
            } else {
                (window_w * 2.0 / 3.0, window_h / 2.0)
            };
            target.text_renderer.queue_text(Section {
                text: vec![Text::new(&n.to_string())
                    .with_color([1.0, 1.0, 1.0, 0.85])
                    .with_scale(120.0)],
                screen_position: pos,
                layout: Layout::default_single_line()
                    .h_align(HorizontalAlign::Center)
                    .v_align(VerticalAlign::Center),
                ..Default::default()
            });
        }

        // Judgement flash next to the hit line.
        if let Some((hit, at)) = &self.last_hit {
            let age = at.elapsed().as_secs_f32();
            if age < 0.6 {
                let label = match (hit.judgement, hit.offset) {
                    (Judgement::Perfect, _) | (_, None) => hit.judgement.label().to_string(),
                    (j, Some(o)) => {
                        let ms = (o * 1000.0).round() as i32;
                        let side = if ms < 0 { "early" } else { "late" };
                        format!("{} · {}ms {}", j.label(), ms.abs(), side)
                    }
                };
                let (r, g, b) = hit.judgement.color();
                let alpha = 1.0 - age / 0.6;
                let color = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, alpha];

                let pos = if target.config.layout == PlayingSceneLayout::Vertical {
                    (window_w / 2.0, window_h - window_h / 5.0 - 40.0)
                } else {
                    (window_w / 3.0, window_h / 2.0)
                };
                target.text_renderer.queue_text(Section {
                    text: vec![Text::new(&label).with_color(color).with_scale(36.0)],
                    screen_position: pos,
                    layout: Layout::default_single_line()
                        .h_align(HorizontalAlign::Center)
                        .v_align(VerticalAlign::Center),
                    ..Default::default()
                });
            }
        }

        // End of song summary.
        if self.player.percentage() >= 1.0 {
            let mut lines = vec![
                "Song complete".to_string(),
                format!("Accuracy {:.1}%", stats.accuracy()),
                format!("Score {}", stats.score),
                String::new(),
                format!(
                    "Perfect {}   Good {}   OK {}   Miss {}   Extra {}",
                    stats.perfect, stats.good, stats.ok, stats.miss, stats.extra
                ),
                format!("Best combo {}", stats.max_combo),
            ];
            if let Some(t) = stats.tendency() {
                lines.push(t);
            }
            if self.new_best {
                lines.push("New personal best!".to_string());
            } else if let Some(best) = &self.previous_best {
                lines.push(format!(
                    "Personal best {:.1}% at {:.0}% speed",
                    best.accuracy,
                    best.speed * 100.0
                ));
            }
            if self.practice_loop.is_active() || self.scorer.skipped_any() {
                lines.push("(Looped or skipped runs don't count towards your best)".to_string());
            }
            lines.push(String::new());
            lines.push("Enter / R: play again     Esc: back to menu".to_string());
            let body = lines.join("\n");

            target.text_renderer.queue_text(Section {
                text: vec![Text::new(&body).with_color(white).with_scale(28.0)],
                screen_position: (window_w / 2.0, window_h / 2.0),
                layout: Layout::default_wrap()
                    .h_align(HorizontalAlign::Center)
                    .v_align(VerticalAlign::Center),
                ..Default::default()
            });
        }
    }

    fn update_progresbar(&mut self, target: &mut Target) {
        let is_vertical = target.config.layout == PlayingSceneLayout::Vertical;
        let window_w = target.window_state.logical_size.width;
        let window_h = target.window_state.logical_size.height;
        let fg_bar_w = window_w * self.player.percentage();

        let mut instances = Vec::with_capacity(5);

        // bar background
        instances.push(QuadInstance {
            position: [0.0, 0.0],
            size: [window_w, 5.0],
            color: Color::from_rgba8(100, 100, 100, 1.0).into_linear_rgba(),
            ..Default::default()
        });

        // bar foreground
        instances.push(QuadInstance {
            position: [0.0, 0.0],
            size: [fg_bar_w, 5.0],
            color: Color::from_rgba8(200, 200, 200, 1.0).into_linear_rgba(),
            ..Default::default()
        });

        // loop range on the progress bar
        if let Some((start, end)) = self.practice_loop.range() {
            let a = self.player.song_time_to_percentage(start - target.config.playback_offset);
            let b = self.player.song_time_to_percentage(end - target.config.playback_offset);
            instances.push(QuadInstance {
                position: [window_w * a, 0.0],
                size: [(window_w * (b - a)).max(2.0), 8.0],
                color: Color::from_rgba8(240, 180, 40, 0.9).into_linear_rgba(),
                ..Default::default()
            });
        } else if let Some(start) = self.practice_loop.start() {
            let a = self.player.song_time_to_percentage(start - target.config.playback_offset);
            instances.push(QuadInstance {
                position: [window_w * a, 0.0],
                size: [3.0, 12.0],
                color: Color::from_rgba8(240, 180, 40, 0.9).into_linear_rgba(),
                ..Default::default()
            });
        }

        if is_vertical {
            // dark panel
            instances.push(QuadInstance {
                position: [0.0, window_h - (window_h / 5.0)],
                size: [window_w, window_h / 5.0],
                color: [0.0, 0.0, 0.0, 0.8],
                ..Default::default()
            });

            // playback pointer
            instances.push(QuadInstance {
                position: [0.0, window_h - (window_h / 5.0)],
                size: [window_w, 1.0],
                color: [0.88, 0.67, 0.03, 0.5],
                ..Default::default()
            });
        } else {
            // dark panel
            instances.push(QuadInstance {
                position: [0.0, 5.0],
                size: [window_w / 3.0, window_h - 5.0],
                color: [0.0, 0.0, 0.0, 0.8],
                ..Default::default()
            });

            // playback pointer
            instances.push(QuadInstance {
                position: [window_w / 3.0, 5.0],
                size: [1.0, window_h - 5.0],
                color: [0.88, 0.67, 0.03, 0.5],
                ..Default::default()
            });
        }

        let hovered = self.control_at_cursor(target);
        for b in self.control_buttons(target) {
            let [x, y, w, h] = b.rect;
            let shade = if Some(b.action) == hovered { 0.28 } else { 0.16 };
            instances.push(QuadInstance {
                position: [x, y],
                size: [w, h],
                color: [shade, shade, shade, 0.92],
                border_radius: [6.0; 4],
            });
        }

        if self.player.percentage() >= 1.0 {
            // backdrop for the end-of-song summary
            let (w, h) = (f32::min(window_w * 0.8, 760.0), 340.0);
            instances.push(QuadInstance {
                position: [(window_w - w) / 2.0, (window_h - h) / 2.0],
                size: [w, h],
                color: [0.0, 0.0, 0.0, 0.85],
                border_radius: [12.0; 4],
            });
        }

        self.quad_pipeline
            .update_instance_buffer(&target.gpu.queue, instances);
    }
}

impl Scene for PlayingScene {
    fn scene_type(&self) -> SceneType {
        SceneType::Playing
    }

    fn start(&mut self) {
        self.player.start();
    }

    fn resize(&mut self, target: &mut Target) {
        let (width, height) = target.window_state.logical_size.into();
        self.drum_roll.resize(LogicalSize::new(width, height - 5.0));
        self.notes.resize(target, self.drum_roll.lanes());
        self.marks
            .resize(target, self.drum_roll.lanes(), &self.played_notes);
    }

    fn update(&mut self, target: &mut Target, delta: Duration) {
        let wait_for_notes = self.player.wait_for_notes();
        if wait_for_notes.are_required_keys_pressed() || !target.config.wait_for_notes {
            self.player.update(target, delta);
        }

        if self.player.percentage() >= 1.0 {
            self.player.pause();
        }

        self.update_progresbar(target);

        self.update_scoring(target);
        self.update_loop(target);

        let playback_offset = self.song_time(target);
        self.notes.update(target, playback_offset);
        self.marks.update(target, playback_offset);
        self.drum_roll
            .update(&target.gpu.queue, target.text_renderer.glyph_brush());

        self.toast_manager.update(target);
        self.queue_hud(target);
    }

    fn render(&mut self, target: &mut Target, view: &wgpu::TextureView) {
        let mut render_pass = target
            .gpu
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: true,
                    },
                })],
                depth_stencil_attachment: None,
            });

        self.drum_roll
            .render(&target.transform_uniform, &mut render_pass);

        self.notes
            .render(&target.transform_uniform, &mut render_pass);

        self.quad_pipeline
            .render(&target.transform_uniform, &mut render_pass);

        self.marks
            .render(&target.transform_uniform, &mut render_pass);
    }

    fn window_event(&mut self, target: &mut Target, event: &WindowEvent) {
        use winit::event::WindowEvent::*;
        use winit::event::{ElementState, VirtualKeyCode};

        match &event {
            KeyboardInput { input, .. } => {
                self.player.keyboard_input(input);

                settings_keyboard_input(target, &mut self.toast_manager, input);

                if input.state == ElementState::Released {
                    match input.virtual_keycode {
                        Some(VirtualKeyCode::Escape) => {
                            target.proxy.send_event(NeothesiaEvent::GoBack);
                        }
                        Some(VirtualKeyCode::Space) => {
                            self.player.pause_resume();
                        }
                        Some(VirtualKeyCode::R) => {
                            self.restart(target);
                        }
                        Some(
                            key @ (VirtualKeyCode::LBracket
                            | VirtualKeyCode::RBracket
                            | VirtualKeyCode::L
                            | VirtualKeyCode::A),
                        ) => {
                            self.loop_keyboard_input(target, key);
                        }
                        Some(VirtualKeyCode::Return) if self.player.percentage() >= 1.0 => {
                            self.restart(target);
                        }
                        _ => {}
                    }
                }
            }
            MouseInput { state, button, .. } => {
                use winit::event::{ElementState, MouseButton};
                let control = self.control_at_cursor(target);
                match (control, state, button) {
                    (Some(control), ElementState::Pressed, MouseButton::Left) => {
                        self.run_control(target, control);
                    }
                    // Releases always reach the player so a progress-bar drag ends.
                    (Some(_), ElementState::Pressed, _) => {}
                    _ => self.player.mouse_input(target, state, button),
                }
            }
            CursorMoved { position, .. } => {
                self.player.handle_cursor_moved(target, position);
            }
            _ => {}
        }
    }

    fn midi_event(&mut self, target: &mut Target, event: &MidiEvent) {
        match event.message {
            // Many devices send NoteOn with velocity 0 instead of NoteOff.
            MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                let note = target.config.map_input_note(key.as_int());
                self.player.wait_for_notes().press_key(
                    midi_player::KeyPressSource::User,
                    note,
                    true,
                );

                if !target.config.mute_drums {
                    self.player
                        .output_manager
                        .borrow_mut()
                        .midi_event(event.channel, event.message);
                }

                let Some(mapping) = get_midi_mapping_for_note(note) else {
                    self.toast_manager.toast(format!(
                        "Unmapped pad: MIDI note {}. Use Pad Setup in the main menu to assign it.",
                        key.as_int()
                    ));
                    return;
                };

                // Noodling while paused shouldn't count against you.
                let in_end_grace = self
                    .finished_at
                    .map_or(false, |t| t.elapsed() < Duration::from_millis(300));
                if self.player.is_paused() && !in_end_grace {
                    return;
                }

                let time = self.song_time(target);
                let result = self
                    .scorer
                    .hit(time, mapping.id, target.config.speed_multiplier);
                self.last_hit = Some((result, Instant::now()));

                self.played_notes.push(PlayedNote {
                    time,
                    mapping,
                    color: result.judgement.color(),
                });

                self.marks
                    .resize(target, self.drum_roll.lanes(), &self.played_notes);
            }
            MidiMessage::NoteOff { key, .. } | MidiMessage::NoteOn { key, .. } => {
                self.player
                    .output_manager
                    .borrow_mut()
                    .midi_event(event.channel, event.message);
                self.player.wait_for_notes().press_key(
                    midi_player::KeyPressSource::User,
                    target.config.map_input_note(key.as_int()),
                    false,
                );
            }
            _ => {}
        }
    }
}

fn settings_keyboard_input(
    target: &mut Target,
    toast_manager: &mut ToastManager,
    input: &KeyboardInput,
) {
    use winit::event::{ElementState, VirtualKeyCode};

    if input.state != ElementState::Released {
        return;
    }

    let virtual_keycode = if let Some(virtual_keycode) = input.virtual_keycode {
        virtual_keycode
    } else {
        return;
    };

    match virtual_keycode {
        VirtualKeyCode::Up | VirtualKeyCode::Down => {
            let amount = if target.window_state.modifers_state.shift() {
                0.5
            } else {
                0.1
            };

            if virtual_keycode == VirtualKeyCode::Up {
                target.config.speed_multiplier += amount;
            } else {
                target.config.speed_multiplier -= amount;
                target.config.speed_multiplier = target.config.speed_multiplier.max(0.0);
            }

            toast_manager.speed_toast(target.config.speed_multiplier);
        }

        VirtualKeyCode::Minus | VirtualKeyCode::Plus | VirtualKeyCode::Equals => {
            let amount = if target.window_state.modifers_state.shift() {
                0.1
            } else {
                0.01
            };

            if virtual_keycode == VirtualKeyCode::Minus {
                target.config.playback_offset -= amount;
            } else {
                target.config.playback_offset += amount;
            }

            toast_manager.offset_toast(target.config.playback_offset);
        }

        _ => {}
    }
}
