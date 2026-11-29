use std::{collections::BTreeMap, fmt::Display, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::output_manager::OutputDescriptor;

#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum PlayingSceneLayout {
    Horizontal,
    Vertical
}

impl Display for PlayingSceneLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlayingSceneLayout::Vertical => write!(f, "Vertical"),
            PlayingSceneLayout::Horizontal => write!(f, "Horizontal")
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct ColorSchema {
    pub cyan: (u8, u8, u8),
    pub dark: (u8, u8, u8),
    pub gray: (u8, u8, u8),
    pub red: (u8, u8, u8),
    pub green: (u8, u8, u8),
    pub yellow: (u8, u8, u8),
    pub blue: (u8, u8, u8),
    pub purple1: (u8, u8, u8),
    pub purple2: (u8, u8, u8),
    pub purple3: (u8, u8, u8),
    pub aqua: (u8, u8, u8),
    pub orange1: (u8, u8, u8),
    pub orange2: (u8, u8, u8),
    pub orange3: (u8, u8, u8),
    pub orange4: (u8, u8, u8),
    pub beige: (u8, u8, u8),
}

/// A song opened from disk, for the Library's recent list.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RecentFile {
    pub path: PathBuf,
    pub name: String,
    pub id: String,
}

/// Best complete run of a song.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BestScore {
    pub name: String,
    pub accuracy: f32,
    pub score: u32,
    pub speed: f32,
}

impl BestScore {
    /// Faster runs beat slower ones; at the same speed, higher accuracy wins.
    pub fn is_better_than(&self, other: &BestScore) -> bool {
        let speed = (self.speed * 100.0).round() as i32;
        let other_speed = (other.speed * 100.0).round() as i32;
        speed > other_speed || (speed == other_speed && self.accuracy > other.accuracy)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_speed_multiplier")]
    pub speed_multiplier: f32,

    #[serde(default = "default_playback_offset")]
    pub playback_offset: f32,

    #[serde(default = "default_wait_for_notes")]
    pub wait_for_notes: bool,

    #[serde(default = "default_guide_notes")]
    pub guide_notes: bool,

    #[serde(default = "default_mute_drums")]
    pub mute_drums: bool,

    #[serde(default = "default_drums_volume")]
    pub drums_volume: u8,

    #[serde(default = "default_music_volume")]
    pub music_volume: u8,

    #[serde(default = "default_metronome_volume")]
    pub metronome_volume: u8,

    #[serde(default = "default_layout")]
    pub layout: PlayingSceneLayout,

    #[serde(default = "default_color_schema")]
    #[serde(skip_serializing)]
    pub color_schema: ColorSchema,

    #[serde(default)]
    #[serde(skip_serializing)]
    pub background_color: (u8, u8, u8),

    #[serde(default = "default_output")]
    pub output: Option<String>,
    pub input: Option<String>,

    pub soundfont_path: Option<PathBuf>,

    /// Remaps notes coming from the user's kit before they are judged.
    /// Key = note the kit sends, value = General MIDI note it should count as.
    /// Use this when a pad on your kit isn't recognised (the app shows the
    /// note number in a toast when you hit an unmapped pad).
    #[serde(default = "default_input_note_map")]
    pub input_note_map: BTreeMap<u8, u8>,

    /// When looping a section, raise the speed after each clean pass.
    #[serde(default)]
    pub auto_speed_up: bool,

    /// Play one bar of metronome clicks before the song starts.
    #[serde(default = "default_true")]
    pub count_in: bool,

    /// Best complete run per song, keyed by the song's content hash.
    #[serde(default)]
    pub best_scores: BTreeMap<String, BestScore>,

    /// Custom lane order (lane ids); empty = default for the layout.
    #[serde(default)]
    pub lane_order: Vec<u8>,

    /// Lanes merged into another lane: lane id -> lane id.
    #[serde(default)]
    pub merged_lanes: BTreeMap<u8, u8>,

    /// Recently opened songs, newest first.
    #[serde(default)]
    pub recent_files: Vec<RecentFile>,
}

impl Default for Config {
    fn default() -> Self {
        Self::new()
    }
}

impl Config {
    pub fn new() -> Self {
        let config: Option<Config> = if let Some(path) = crate::utils::resources::settings_ron() {
            if let Ok(file) = std::fs::read_to_string(path) {
                match ron::from_str(&file) {
                    Ok(config) => Some(config),
                    Err(err) => {
                        log::error!("{:#?}", err);
                        None
                    }
                }
            } else {
                None
            }
        } else {
            None
        };

        config.unwrap_or_else(|| Self {
            speed_multiplier: default_speed_multiplier(),
            playback_offset: default_playback_offset(),
            wait_for_notes: default_wait_for_notes(),
            guide_notes: default_guide_notes(),
            mute_drums: default_mute_drums(),
            drums_volume: default_drums_volume(),
            music_volume: default_music_volume(),
            metronome_volume: default_metronome_volume(),
            layout: default_layout(),
            color_schema: default_color_schema(),
            background_color: Default::default(),
            output: default_output(),
            input: None,
            soundfont_path: None,
            input_note_map: default_input_note_map(),
            auto_speed_up: false,
            count_in: true,
            best_scores: BTreeMap::new(),
            lane_order: Vec::new(),
            merged_lanes: BTreeMap::new(),
            recent_files: Vec::new(),
        })
    }

    /// Push lane order/merges to the note mapping used across the app.
    pub fn apply_lane_config(&self) {
        crate::scene::playing_scene::midi_mapping::set_lane_config(
            crate::scene::playing_scene::midi_mapping::LaneConfig {
                order: self.lane_order.clone(),
                merged: self.merged_lanes.clone(),
            },
        );
    }

    /// Remember a song opened from disk (keeps the 8 most recent).
    pub fn add_recent(&mut self, midi: &lib_midi::Midi) {
        let Some(path) = midi.path.clone() else { return };
        self.recent_files.retain(|r| r.path != path);
        self.recent_files.insert(
            0,
            RecentFile {
                path,
                name: midi.name.clone(),
                id: midi.id.clone(),
            },
        );
        self.recent_files.truncate(8);
    }

    pub fn set_output(&mut self, v: &OutputDescriptor) {
        if let OutputDescriptor::DummyOutput = v {
            self.output = None;
        } else {
            self.output = Some(v.to_string());
        }
    }

    /// The note a user's pad hit should be judged as.
    pub fn map_input_note(&self, note: u8) -> u8 {
        self.input_note_map.get(&note).copied().unwrap_or(note)
    }

    pub fn set_input<D: std::fmt::Display>(&mut self, v: Option<D>) {
        self.input = v.map(|v| v.to_string());
    }
}

impl Drop for Config {
    fn drop(&mut self) {
        if let Ok(s) = ron::ser::to_string_pretty(self, Default::default()) {
            if let Some(path) = crate::utils::resources::settings_ron() {
                std::fs::create_dir_all(path.parent().unwrap()).ok();
                std::fs::write(path, s).ok();
            }
        }
    }
}

fn default_speed_multiplier() -> f32 {
    1.0
}

fn default_playback_offset() -> f32 {
    0.0
}

fn default_wait_for_notes() -> bool {
    false
}

fn default_guide_notes() -> bool {
    false
}

fn default_mute_drums() -> bool {
    true
}

fn default_music_volume() -> u8 {
    40
}

fn default_drums_volume() -> u8 {
    100
}

fn default_metronome_volume() -> u8 {
    127
}

fn default_layout() -> PlayingSceneLayout {
    PlayingSceneLayout::Horizontal
}

pub const fn default_color_schema() -> ColorSchema {
    ColorSchema {
        cyan: (93, 188, 255),
        dark: (48, 124, 255),
        gray: (146, 131, 116),
        red: (204, 36, 29),
        green: (152, 151, 26),
        yellow: (215, 153, 33),
        blue: (69, 133, 136),
        purple1: (211, 134, 155),
        purple2: (177, 98, 134),
        purple3: (143, 63, 113),
        aqua: (104, 157, 106),
        orange1: (254, 128, 25),
        orange2: (214, 93, 14),
        orange3: (175, 58, 3),
        orange4: (130, 44, 4),
        beige: (235, 219, 178),
    }
}

fn default_output() -> Option<String> {
    Some("Buildin Synth".into())
}

/// Extra notes common e-kits send that aren't in the built-in lane mapping.
pub fn default_input_note_map() -> BTreeMap<u8, u8> {
    BTreeMap::from([
        // Cross-stick / side stick counts as a snare hit.
        (37, 38),
        // Roland TD-series floor tom rim.
        (58, 41),
    ])
}

fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::BestScore;

    fn best(accuracy: f32, speed: f32) -> BestScore {
        BestScore {
            name: "song".into(),
            accuracy,
            score: 0,
            speed,
        }
    }

    #[test]
    fn faster_runs_rank_higher() {
        assert!(best(80.0, 1.0).is_better_than(&best(99.0, 0.75)));
        assert!(best(95.0, 0.75).is_better_than(&best(90.0, 0.75)));
        assert!(!best(90.0, 0.75).is_better_than(&best(90.0, 0.75)));
    }
}
