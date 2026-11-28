use std::{collections::BTreeMap, sync::RwLock};

use crate::config::{default_color_schema, ColorSchema};

#[derive(Clone, Copy)]
pub struct MidiMapping {
    pub id: u8,
    pub name: &'static str,
    pub note: u8,
    pub alt_note: u8,
    /// Further GM notes that belong on this lane (e.g. cross-stick on snare).
    pub extra_notes: &'static [u8],
    pub color: (u8, u8, u8),
}

impl MidiMapping {
    pub fn accept_notes(&self, notes: Vec<u8>) -> bool {
        notes.iter().any(|n| self.accept_note(*n))
    }

    pub fn accept_note(&self, note: u8) -> bool {
        self.note == note || self.alt_note == note || self.extra_notes.contains(&note)
    }
}

impl PartialEq for MidiMapping {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name 
            && self.note == other.note 
            && self.alt_note == other.alt_note
    }
}

impl Eq for MidiMapping { }

const COLOR_SCHEMA: ColorSchema = default_color_schema();

const MAPPINGS: [MidiMapping; 12] = [
    MidiMapping {
        id: 0,
        name: "Crash Cymbal 1",
        note: 49,
        alt_note: 55,
        extra_notes: &[],
        color: COLOR_SCHEMA.orange1,
    },
    MidiMapping {
        id: 1,
        name: "Ride Cymbal",
        note: 51,
        alt_note: 59,
        extra_notes: &[],
        color: COLOR_SCHEMA.orange2,
    },
    MidiMapping {
        id: 2,
        name: "Crash Cymbal 2",
        note: 57,
        alt_note: 52,
        extra_notes: &[],
        color: COLOR_SCHEMA.orange3,
    },
    MidiMapping {
        id: 3,
        name: "Ride Bell",
        note: 53,
        alt_note: 53,
        extra_notes: &[],
        color: COLOR_SCHEMA.orange4,
    },
    MidiMapping {
        id: 4,
        name: "High Tom",
        note: 48,
        alt_note: 50,
        extra_notes: &[],
        color: COLOR_SCHEMA.purple1,
    },
    MidiMapping {
        id: 5,
        name: "Mid Tom",
        note: 47,
        alt_note: 45,
        extra_notes: &[],
        color: COLOR_SCHEMA.purple2,
    },
    MidiMapping {
        id: 6,
        name: "Low Tom",
        note: 41,
        alt_note: 43,
        extra_notes: &[],
        color: COLOR_SCHEMA.purple3,
    },
    MidiMapping {
        id: 7,
        name: "Open Hi-Hat",
        note: 46,
        alt_note: 26,
        extra_notes: &[],
        color: COLOR_SCHEMA.green,
    },
    MidiMapping {
        id: 8,
        name: "Closed Hi-Hat",
        note: 42,
        alt_note: 22,
        extra_notes: &[],
        color: COLOR_SCHEMA.beige,
    },
    MidiMapping {
        id: 9,
        name: "Snare Drum",
        note: 38,
        alt_note: 40,
        extra_notes: &[37, 39],
        color: COLOR_SCHEMA.blue,
    },
    MidiMapping {
        id: 10,
        name: "Pedal Hi-Hat",
        note: 44,
        alt_note: 44,
        extra_notes: &[],
        color: COLOR_SCHEMA.cyan,
    },
    MidiMapping {
        id: 11,
        name: "Bass Drum",
        note: 35,
        alt_note: 36,
        extra_notes: &[],
        color: COLOR_SCHEMA.yellow,
    },
];

/// User lane configuration (upstream #1, #2): lane order and merged lanes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LaneConfig {
    /// Lane ids in display order. Empty = built-in default order.
    pub order: Vec<u8>,
    /// Lane id -> lane id it is merged into (e.g. Crash 2 -> Crash 1).
    pub merged: BTreeMap<u8, u8>,
}

static LANE_CONFIG: RwLock<Option<LaneConfig>> = RwLock::new(None);

pub fn set_lane_config(config: LaneConfig) {
    if let Ok(mut c) = LANE_CONFIG.write() {
        *c = Some(config);
    }
}

pub fn lane_config() -> LaneConfig {
    LANE_CONFIG
        .read()
        .ok()
        .and_then(|c| c.clone())
        .unwrap_or_default()
}

/// Kit-layout order (left to right), used for the vertical layout by default.
pub const DEFAULT_VERTICAL_ORDER: [u8; 12] = [0, 10, 7, 8, 9, 4, 5, 11, 6, 1, 3, 2];
/// Cymbals at the top, kick at the bottom; horizontal layout default.
pub const DEFAULT_HORIZONTAL_ORDER: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

pub fn mapping_by_id(id: u8) -> Option<MidiMapping> {
    MAPPINGS.iter().find(|m| m.id == id).copied()
}

/// Lane ids in display order, honouring a custom order (any lanes missing
/// from it are appended) and leaving out merged lanes.
pub fn lane_order(vertical: bool) -> Vec<u8> {
    let config = lane_config();
    let default: &[u8] = if vertical {
        &DEFAULT_VERTICAL_ORDER
    } else {
        &DEFAULT_HORIZONTAL_ORDER
    };
    let mut order: Vec<u8> = config
        .order
        .iter()
        .copied()
        .filter(|id| (*id as usize) < MAPPINGS.len())
        .collect();
    for id in default {
        if !order.contains(id) {
            order.push(*id);
        }
    }
    order.dedup();
    order.retain(|id| !config.merged.contains_key(id));
    order
}

/// Follow merges to the lane a lane id is actually shown/judged as.
fn resolve(id: u8, merged: &BTreeMap<u8, u8>) -> u8 {
    let mut id = id;
    // Bounded to avoid loops in a hand-edited config.
    for _ in 0..MAPPINGS.len() {
        match merged.get(&id) {
            Some(&to) if to != id => id = to,
            _ => break,
        }
    }
    id
}

pub fn get_all_midi_mappings(vertical: bool) -> Vec<MidiMapping> {
    lane_order(vertical)
        .into_iter()
        .filter_map(mapping_by_id)
        .collect()
}

/// Lanes needed for the given song notes, in display order.
pub fn get_midi_mappings(notes: Vec<u8>, vertical: bool) -> Vec<MidiMapping> {
    let used: Vec<u8> = notes
        .iter()
        .filter_map(|n| get_midi_mapping_for_note(*n))
        .map(|m| m.id)
        .collect();
    get_all_midi_mappings(vertical)
        .into_iter()
        .filter(|m| used.contains(&m.id))
        .collect()
}

/// The lane a note is shown and judged on (after lane merges).
pub fn get_midi_mapping_for_note(note: u8) -> Option<MidiMapping> {
    let raw = MAPPINGS.iter().find(|i| i.accept_note(note))?;
    let merged = lane_config().merged;
    mapping_by_id(resolve(raw.id, &merged))
}

/// The lane a note belongs to before merges are applied.
pub fn raw_mapping_for_note(note: u8) -> Option<MidiMapping> {
    MAPPINGS.iter().find(|i| i.accept_note(note)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Tests share the global config, so run everything in one test.
    #[test]
    fn lane_config_order_and_merges() {
        set_lane_config(LaneConfig::default());
        assert_eq!(get_midi_mapping_for_note(57).unwrap().name, "Crash Cymbal 2");
        assert_eq!(lane_order(true), DEFAULT_VERTICAL_ORDER.to_vec());

        // Merge Crash 2 (id 2) into Crash 1 (id 0); put the kick first.
        set_lane_config(LaneConfig {
            order: vec![11],
            merged: BTreeMap::from([(2, 0)]),
        });
        assert_eq!(get_midi_mapping_for_note(57).unwrap().name, "Crash Cymbal 1");
        assert_eq!(raw_mapping_for_note(57).unwrap().name, "Crash Cymbal 2");
        let order = lane_order(false);
        assert_eq!(order[0], 11);
        assert!(!order.contains(&2));
        assert_eq!(order.len(), 11);

        let lanes = get_midi_mappings(vec![49, 57, 36], false);
        let names: Vec<_> = lanes.iter().map(|m| m.name).collect();
        assert_eq!(names, vec!["Bass Drum", "Crash Cymbal 1"]);

        // A merge loop in a hand-edited file doesn't hang.
        set_lane_config(LaneConfig {
            order: vec![],
            merged: BTreeMap::from([(0, 2), (2, 0)]),
        });
        let _ = get_midi_mapping_for_note(49);

        set_lane_config(LaneConfig::default());
    }
}
