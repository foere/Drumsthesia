//! Pad setup: learn which pads on the user's kit go to which lane, reorder
//! lanes and merge lanes, without editing settings files (upstream #1, #2).

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use lib_midi::MidiEvent;
use midly::MidiMessage;
use neothesia_pipelines::quad::{QuadInstance, QuadPipeline};
use wgpu_glyph::{HorizontalAlign, Layout, Section, Text, VerticalAlign};
use winit::event::{ElementState, VirtualKeyCode, WindowEvent};

use super::{
    playing_scene::midi_mapping::{
        mapping_by_id, raw_mapping_for_note, MidiMapping, DEFAULT_HORIZONTAL_ORDER,
        DEFAULT_VERTICAL_ORDER,
    },
    Scene, SceneType,
};
use crate::{config::PlayingSceneLayout, target::Target, NeothesiaEvent};

#[derive(PartialEq, Eq, Clone, Copy)]
enum Mode {
    /// Hitting a pad assigns it to the selected lane.
    Learn,
    /// Hitting a pad just shows which lane it plays.
    Test,
}

struct Calibration {
    start: Instant,
    clicks_sent: usize,
    hits: Vec<f32>,
}

pub struct PadSetupScene {
    calibration: Option<Calibration>,
    quad_pipeline: QuadPipeline,
    selected: usize,
    mode: Mode,
    /// (raw note, lane id it went to, when)
    last_hit: Option<(u8, Option<u8>, Instant)>,
    message: Option<(String, Instant)>,
}

/// Make kit note `note` play `lane` by updating the input remap.
fn learn_note(map: &mut BTreeMap<u8, u8>, lane: &MidiMapping, note: u8) {
    if lane.accept_note(note) {
        // The pad already sends this lane's own note: drop any remap.
        map.remove(&note);
    } else {
        map.insert(note, lane.note);
    }
}

const ROW_H: f32 = 34.0;
const TOP: f32 = 150.0;

impl PadSetupScene {
    pub fn new(target: &mut Target) -> Self {
        Self {
            quad_pipeline: QuadPipeline::new(&target.gpu, &target.transform_uniform),
            calibration: None,
            selected: 0,
            mode: Mode::Learn,
            last_hit: None,
            message: None,
        }
    }

    fn vertical(target: &Target) -> bool {
        target.config.layout == PlayingSceneLayout::Vertical
    }

    /// All 12 lanes in display order, merged lanes included.
    fn full_order(target: &Target) -> Vec<u8> {
        let default: &[u8] = if Self::vertical(target) {
            &DEFAULT_VERTICAL_ORDER
        } else {
            &DEFAULT_HORIZONTAL_ORDER
        };
        let mut order: Vec<u8> = target
            .config
            .lane_order
            .iter()
            .copied()
            .filter(|id| default.contains(id))
            .collect();
        for id in default {
            if !order.contains(id) {
                order.push(*id);
            }
        }
        order
    }

    fn start_calibration(&mut self, target: &mut Target) {
        use lib_midi::metronome::*;
        let mut out = target.output_manager.borrow_mut();
        out.midi_event(
            METRONOME_CHANNEL,
            MidiMessage::ProgramChange {
                program: midly::num::u7::new(METRONOME_PROGRAM),
            },
        );
        out.midi_event(
            METRONOME_CHANNEL,
            MidiMessage::Controller {
                controller: midly::num::u7::new(7),
                value: midly::num::u7::new(127),
            },
        );
        drop(out);
        self.calibration = Some(Calibration {
            start: Instant::now(),
            clicks_sent: 0,
            hits: Vec::new(),
        });
        self.message = None;
    }

    /// Play due clicks; finish and apply the result when done.
    fn update_calibration(&mut self, target: &mut Target) {
        use crate::calibration::{self, CLICKS};
        use lib_midi::metronome::*;
        let Some(cal) = &mut self.calibration else { return };
        let t = cal.start.elapsed().as_secs_f32();

        while cal.clicks_sent < CLICKS && calibration::click_time(cal.clicks_sent) <= t {
            let accent = cal.clicks_sent % 4 == 0;
            let key = midly::num::u7::new(if accent { ACCENT_KEY } else { REGULAR_KEY });
            let mut out = target.output_manager.borrow_mut();
            out.midi_event(
                METRONOME_CHANNEL,
                MidiMessage::NoteOn {
                    key,
                    vel: midly::num::u7::new(if accent { 127 } else { 100 }),
                },
            );
            out.midi_event(
                METRONOME_CHANNEL,
                MidiMessage::NoteOff {
                    key,
                    vel: midly::num::u7::new(0),
                },
            );
            cal.clicks_sent += 1;
        }

        if t > calibration::click_time(CLICKS - 1) + 0.6 {
            let hits = std::mem::take(&mut cal.hits);
            self.calibration = None;
            match calibration::measure(&hits) {
                Some(late) => {
                    let offset = calibration::offset_for(late);
                    target.config.playback_offset = offset;
                    self.say(format!(
                        "Your hits arrive {:.0}ms {}. Offset set to {:+.3}s (fine-tune in a song with -/+).",
                        late.abs() * 1000.0,
                        if late >= 0.0 { "late" } else { "early" },
                        offset
                    ));
                }
                None => self.say(
                    "Not enough hits to calibrate. Press C and hit any pad along with every click.",
                ),
            }
        }
    }

    fn say(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), Instant::now()));
    }

    /// The raw lane a kit note currently plays (after the input remap, before merges).
    fn lane_for_kit_note(target: &Target, note: u8) -> Option<u8> {
        raw_mapping_for_note(target.config.map_input_note(note)).map(|m| m.id)
    }

    fn learn(&mut self, target: &mut Target, note: u8) {
        let order = Self::full_order(target);
        let Some(lane) = order.get(self.selected).and_then(|id| mapping_by_id(*id)) else {
            return;
        };
        learn_note(&mut target.config.input_note_map, &lane, note);
        self.say(format!(
            "Note {} -> {}. Hit other zones of this pad too, or press Enter for the next lane.",
            note, lane.name
        ));
    }

    fn move_selected(&mut self, target: &mut Target, up: bool) {
        let mut order = Self::full_order(target);
        let i = self.selected;
        let j = if up {
            i.checked_sub(1)
        } else {
            (i + 1 < order.len()).then_some(i + 1)
        };
        if let Some(j) = j {
            order.swap(i, j);
            self.selected = j;
            target.config.lane_order = order;
            target.config.apply_lane_config();
        }
    }

    fn toggle_merge(&mut self, target: &mut Target) {
        let order = Self::full_order(target);
        let id = order[self.selected];
        let name = mapping_by_id(id).map_or("", |m| m.name);
        if target.config.merged_lanes.remove(&id).is_some() {
            self.say(format!("{} is its own lane again", name));
        } else {
            // Merge into the nearest lane above that isn't itself merged.
            let into = order[..self.selected]
                .iter()
                .rev()
                .find(|l| !target.config.merged_lanes.contains_key(l));
            match into {
                Some(&into) => {
                    target.config.merged_lanes.insert(id, into);
                    self.say(format!(
                        "{} now counts as {}",
                        name,
                        mapping_by_id(into).map_or("", |m| m.name)
                    ));
                }
                None => self.say("Move this lane below the lane to merge it into first"),
            }
        }
        target.config.apply_lane_config();
    }

    fn clear_lane(&mut self, target: &mut Target) {
        let order = Self::full_order(target);
        let id = order[self.selected];
        let before = target.config.input_note_map.len();
        target
            .config
            .input_note_map
            .retain(|_, to| raw_mapping_for_note(*to).map(|m| m.id) != Some(id));
        let removed = before - target.config.input_note_map.len();
        self.say(format!("Removed {} learned pad(s) from this lane", removed));
    }

    fn reset_all(&mut self, target: &mut Target) {
        target.config.input_note_map = crate::config::default_input_note_map();
        target.config.lane_order.clear();
        target.config.merged_lanes.clear();
        target.config.apply_lane_config();
        self.selected = 0;
        self.say("Pads and lanes reset to defaults");
    }

    fn row_text(target: &Target, id: u8) -> (String, String) {
        let Some(m) = mapping_by_id(id) else {
            return (String::new(), String::new());
        };
        if let Some(into) = target.config.merged_lanes.get(&id) {
            return (
                m.name.to_string(),
                format!("merged into {}", mapping_by_id(*into).map_or("?", |m| m.name)),
            );
        }
        let mut defaults = vec![m.note];
        if m.alt_note != m.note {
            defaults.push(m.alt_note);
        }
        // Default notes remapped to another lane no longer play this one.
        defaults.retain(|n| Self::lane_for_kit_note(target, *n) == Some(id));

        let learned: Vec<u8> = target
            .config
            .input_note_map
            .iter()
            .filter(|(_, to)| raw_mapping_for_note(**to).map(|m| m.id) == Some(id))
            .map(|(from, _)| *from)
            .collect();

        let list = |v: &[u8]| v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
        let mut pads = String::new();
        if !defaults.is_empty() {
            pads += &format!("default {}", list(&defaults));
        }
        if !learned.is_empty() {
            if !pads.is_empty() {
                pads += "   ";
            }
            pads += &format!("learned {}", list(&learned));
        }
        if pads.is_empty() {
            pads = "no pads".into();
        }
        (m.name.to_string(), pads)
    }
}

impl Scene for PadSetupScene {
    fn scene_type(&self) -> SceneType {
        SceneType::PadSetup
    }

    fn update(&mut self, target: &mut Target, _delta: Duration) {
        self.update_calibration(target);
        let w = target.window_state.logical_size.width;
        let order = Self::full_order(target);
        let left = (w / 2.0 - 340.0).max(16.0);
        let width = (w - 2.0 * left).min(680.0);

        let mut quads = vec![QuadInstance {
            position: [left - 10.0, TOP + self.selected as f32 * ROW_H - 4.0],
            size: [width + 20.0, ROW_H],
            color: [0.25, 0.22, 0.12, 1.0],
            border_radius: [6.0; 4],
        }];

        // Flash the lane the last hit went to.
        if let Some((_, Some(lane), at)) = self.last_hit {
            let age = at.elapsed().as_secs_f32();
            if age < 0.4 {
                if let Some(row) = order.iter().position(|l| {
                    *l == lane || target.config.merged_lanes.get(l) == Some(&lane)
                }) {
                    let a = 0.6 * (1.0 - age / 0.4);
                    quads.push(QuadInstance {
                        position: [left - 10.0, TOP + row as f32 * ROW_H - 4.0],
                        size: [width + 20.0, ROW_H],
                        color: [0.3 * a, 0.85 * a, 0.4 * a, a],
                        border_radius: [6.0; 4],
                    });
                }
            }
        }
        // Visual pulse on each calibration click, in case audio is off.
        if let Some(cal) = &self.calibration {
            let t = cal.start.elapsed().as_secs_f32();
            if let Some(k) = cal.clicks_sent.checked_sub(1) {
                let since = t - crate::calibration::click_time(k);
                if since < 0.15 {
                    let a = 1.0 - since / 0.15;
                    let size = 26.0;
                    quads.push(QuadInstance {
                        position: [w / 2.0 - size / 2.0, 110.0],
                        size: [size, size],
                        color: [0.95 * a, 0.75 * a, 0.3 * a, a],
                        border_radius: [size / 2.0; 4],
                    });
                }
            }
        }

        self.quad_pipeline
            .update_instance_buffer(&target.gpu.queue, quads);

        let white = [1.0, 1.0, 1.0, 1.0];
        let grey = [0.6, 0.6, 0.6, 1.0];
        let tr = &mut target.text_renderer;

        tr.queue_text(Section {
            text: vec![Text::new("Pad Setup").with_color(white).with_scale(40.0)],
            screen_position: (w / 2.0, 30.0),
            layout: Layout::default_single_line().h_align(HorizontalAlign::Center),
            ..Default::default()
        });
        let calibrating = self.calibration.as_ref().map(|c| {
            let measured = c.clicks_sent.saturating_sub(crate::calibration::WARM_UP);
            format!(
                "CALIBRATING: hit any pad exactly on each click ({}/{})",
                measured,
                crate::calibration::CLICKS - crate::calibration::WARM_UP
            )
        });
        let subtitle = match (&calibrating, self.mode) {
            (Some(c), _) => c.as_str(),
            (None, Mode::Learn) => "LEARN: hit each pad on your kit while its lane is highlighted",
            (None, Mode::Test) => "TEST: hit pads to check which lane they play",
        };
        tr.queue_text(Section {
            text: vec![Text::new(subtitle)
                .with_color([0.95, 0.75, 0.3, 1.0])
                .with_scale(20.0)],
            screen_position: (w / 2.0, 82.0),
            layout: Layout::default_single_line().h_align(HorizontalAlign::Center),
            ..Default::default()
        });

        let rows: Vec<(String, String, bool)> = order
            .iter()
            .map(|id| {
                let (name, pads) = Self::row_text(target, *id);
                (name, pads, target.config.merged_lanes.contains_key(id))
            })
            .collect();
        let tr = &mut target.text_renderer;
        for (i, (name, pads, merged)) in rows.iter().enumerate() {
            let y = TOP + i as f32 * ROW_H + ROW_H / 2.0 - 4.0;
            let color = if *merged { grey } else { white };
            tr.queue_text(Section {
                text: vec![Text::new(name).with_color(color).with_scale(22.0)],
                screen_position: (left, y),
                layout: Layout::default_single_line().v_align(VerticalAlign::Center),
                ..Default::default()
            });
            tr.queue_text(Section {
                text: vec![Text::new(pads).with_color(grey).with_scale(18.0)],
                screen_position: (left + width, y),
                layout: Layout::default_single_line()
                    .h_align(HorizontalAlign::Right)
                    .v_align(VerticalAlign::Center),
                ..Default::default()
            });
        }

        let mut y = TOP + rows.len() as f32 * ROW_H + 16.0;
        let status = match (&self.message, &self.last_hit) {
            (Some((m, at)), _) if at.elapsed() < Duration::from_secs(5) => Some(m.clone()),
            (_, Some((note, lane, at))) if at.elapsed() < Duration::from_secs(5) => Some(format!(
                "Note {} plays {}",
                note,
                lane.and_then(mapping_by_id).map_or("nothing (unmapped)", |m| m.name)
            )),
            _ => None,
        };
        if let Some(status) = status {
            tr.queue_text(Section {
                text: vec![Text::new(&status).with_color(white).with_scale(20.0)],
                screen_position: (w / 2.0, y),
                layout: Layout::default_single_line().h_align(HorizontalAlign::Center),
                ..Default::default()
            });
        }
        y += 34.0;

        let help = "Up/Down: select lane    Enter: next lane    Shift+Up/Down: move lane\n\
                    M: merge into lane above / unmerge    Backspace: forget learned pads\n\
                    T: learn / test mode    C: calibrate latency    R: reset everything    Esc: done";
        tr.queue_text(Section {
            text: vec![Text::new(help).with_color(grey).with_scale(17.0)],
            screen_position: (w / 2.0, y),
            layout: Layout::default_wrap().h_align(HorizontalAlign::Center),
            ..Default::default()
        });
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
        self.quad_pipeline
            .render(&target.transform_uniform, &mut render_pass);
    }

    fn window_event(&mut self, target: &mut Target, event: &WindowEvent) {
        let WindowEvent::KeyboardInput { input, .. } = event else {
            return;
        };
        if input.state != ElementState::Pressed {
            return;
        }
        let shift = target.window_state.modifers_state.shift();
        let lanes = Self::full_order(target).len();
        match input.virtual_keycode {
            Some(VirtualKeyCode::Up) if shift => self.move_selected(target, true),
            Some(VirtualKeyCode::Down) if shift => self.move_selected(target, false),
            Some(VirtualKeyCode::Up) => self.selected = self.selected.saturating_sub(1),
            Some(VirtualKeyCode::Down) | Some(VirtualKeyCode::Return) => {
                self.selected = (self.selected + 1).min(lanes - 1)
            }
            Some(VirtualKeyCode::M) => self.toggle_merge(target),
            Some(VirtualKeyCode::Back) | Some(VirtualKeyCode::Delete) => self.clear_lane(target),
            Some(VirtualKeyCode::T) => {
                self.mode = if self.mode == Mode::Learn {
                    Mode::Test
                } else {
                    Mode::Learn
                };
                self.message = None;
            }
            Some(VirtualKeyCode::R) => self.reset_all(target),
            Some(VirtualKeyCode::C) => self.start_calibration(target),
            Some(VirtualKeyCode::Escape) => target.proxy.send_event(NeothesiaEvent::GoBack),
            _ => {}
        }
    }

    fn midi_event(&mut self, target: &mut Target, event: &MidiEvent) {
        let MidiMessage::NoteOn { key, vel } = event.message else {
            return;
        };
        if vel.as_int() == 0 {
            return;
        }
        let note = key.as_int();
        if let Some(cal) = &mut self.calibration {
            cal.hits.push(cal.start.elapsed().as_secs_f32());
            return;
        }
        if self.mode == Mode::Learn {
            self.learn(target, note);
        } else {
            self.message = None;
        }
        // The lane it now plays, after merges.
        let lane = super::playing_scene::midi_mapping::get_midi_mapping_for_note(
            target.config.map_input_note(note),
        )
        .map(|m| m.id);
        self.last_hit = Some((note, lane, Instant::now()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::playing_scene::midi_mapping::get_midi_mapping_for_note;

    #[test]
    fn learning_remaps_and_unmaps() {
        let snare = mapping_by_id(9).unwrap();
        let kick = mapping_by_id(11).unwrap();
        let mut map = BTreeMap::new();

        // An unknown pad (note 58) learned as snare.
        learn_note(&mut map, &snare, 58);
        assert_eq!(map.get(&58), Some(&38));
        assert_eq!(get_midi_mapping_for_note(map[&58]).unwrap().id, 9);

        // Re-learning the same pad as kick moves it.
        learn_note(&mut map, &kick, 58);
        assert_eq!(map.get(&58), Some(&kick.note));

        // A pad that already sends the lane's own note needs no entry.
        map.insert(38, 36);
        learn_note(&mut map, &snare, 38);
        assert!(!map.contains_key(&38));
    }
}
