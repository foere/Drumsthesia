//! Latency calibration: the player hits along with clicks and we measure how
//! late their hits arrive (audio output + MIDI input latency).

/// Clicks at this interval (100 BPM).
pub const INTERVAL: f32 = 0.6;
/// Clicks that are just a count-in and aren't measured.
pub const WARM_UP: usize = 4;
/// Total clicks, including the warm-up.
pub const CLICKS: usize = 16;
/// Hits further than this from any click are ignored.
const WINDOW: f32 = 0.25;
/// Need at least this many usable hits for a result.
const MIN_HITS: usize = 6;

/// Time of click `k`, in seconds from the start of calibration.
pub fn click_time(k: usize) -> f32 {
    0.5 + k as f32 * INTERVAL
}

/// Median lateness of `hits` (seconds since start) relative to the nearest
/// measured click. Positive = hits arrive late. `None` if too few hits.
pub fn measure(hits: &[f32]) -> Option<f32> {
    let clicks: Vec<f32> = (WARM_UP..CLICKS).map(click_time).collect();
    let mut offsets: Vec<f32> = hits
        .iter()
        .filter_map(|&h| {
            clicks
                .iter()
                .map(|&c| h - c)
                .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                .filter(|d| d.abs() <= WINDOW)
        })
        .collect();
    if offsets.len() < MIN_HITS {
        return None;
    }
    offsets.sort_by(f32::total_cmp);
    let mid = offsets.len() / 2;
    Some(if offsets.len() % 2 == 0 {
        (offsets[mid - 1] + offsets[mid]) / 2.0
    } else {
        offsets[mid]
    })
}

/// The `playback_offset` setting that cancels out a measured lateness,
/// rounded to 5ms.
pub fn offset_for(lateness: f32) -> f32 {
    (-lateness * 200.0).round() / 200.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_median_lateness() {
        // Consistently ~40ms late, with one wild hit and warm-up hits ignored.
        let mut hits: Vec<f32> = (WARM_UP..CLICKS).map(|k| click_time(k) + 0.04).collect();
        hits[3] += 0.03;
        hits.push(click_time(0) - 0.2); // warm-up click: nearest measured click is far away
        hits.push(click_time(8) + 0.29); // outside the window
        let late = measure(&hits).unwrap();
        assert!((late - 0.04).abs() < 0.002, "{late}");
        assert_eq!(offset_for(late), -0.04);
    }

    #[test]
    fn early_hits_give_positive_offset() {
        let hits: Vec<f32> = (WARM_UP..CLICKS).map(|k| click_time(k) - 0.02).collect();
        assert_eq!(offset_for(measure(&hits).unwrap()), 0.02);
    }

    #[test]
    fn too_few_hits() {
        assert_eq!(measure(&[click_time(5), click_time(6)]), None);
    }
}
