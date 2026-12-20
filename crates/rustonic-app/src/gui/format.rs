//! Text for readouts. Pure functions, so they are tested without a window.

use super::session::MIN_DB;

/// `mm:ss.t`, for example `01:05.3`.
pub fn time(seconds: f64) -> String {
    let seconds = seconds.max(0.0);
    let minutes = (seconds / 60.0).floor() as u64;
    format!("{minutes:02}:{:04.1}", seconds - minutes as f64 * 60.0)
}

/// Bar and beat in 4/4, counting from 1, for example `3.2`.
pub fn bar_beat(seconds: f64, tempo_bpm: f64) -> String {
    let beats = (seconds.max(0.0) * tempo_bpm / 60.0).floor() as u64;
    format!("{}.{}", beats / 4 + 1, beats % 4 + 1)
}

/// A fader value, for example `-6.0 dB`. At the bottom of the scale it reads `-inf dB`.
pub fn db(value: f32) -> String {
    if value <= MIN_DB {
        "-inf dB".to_string()
    } else {
        format!("{value:+.1} dB")
    }
}

/// A peak level as decibels, for example `-12.3 dB`.
pub fn peak_db(level: f32) -> String {
    if level <= 0.0 {
        "-inf dB".to_string()
    } else {
        format!("{:+.1} dB", 20.0 * level.log10())
    }
}

/// Pan as `L60`, `C` or `R25`.
pub fn pan(value: f32) -> String {
    let percent = (value.abs() * 100.0).round() as i32;
    match percent {
        0 => "C".to_string(),
        _ if value < 0.0 => format!("L{percent}"),
        _ => format!("R{percent}"),
    }
}

/// Seconds between ruler ticks so that labels are at least `min_pixels` apart.
pub fn ruler_step(pixels_per_second: f64, min_pixels: f64) -> f64 {
    const STEPS: [f64; 12] = [
        0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0,
    ];
    STEPS
        .into_iter()
        .find(|step| step * pixels_per_second >= min_pixels)
        .unwrap_or(3600.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_is_minutes_seconds_tenths() {
        assert_eq!(time(0.0), "00:00.0");
        assert_eq!(time(65.34), "01:05.3");
        assert_eq!(time(600.0), "10:00.0");
        assert_eq!(time(-3.0), "00:00.0");
    }

    #[test]
    fn bars_and_beats_count_from_one() {
        // 120 BPM: two beats per second.
        assert_eq!(bar_beat(0.0, 120.0), "1.1");
        assert_eq!(bar_beat(0.5, 120.0), "1.2");
        assert_eq!(bar_beat(2.0, 120.0), "2.1");
        assert_eq!(bar_beat(4.25, 120.0), "3.1");
    }

    #[test]
    fn decibels_read_sensibly() {
        assert_eq!(db(0.0), "+0.0 dB");
        assert_eq!(db(-6.04), "-6.0 dB");
        assert_eq!(db(6.0), "+6.0 dB");
        assert_eq!(db(-60.0), "-inf dB");
        assert_eq!(peak_db(1.0), "+0.0 dB");
        assert_eq!(peak_db(0.5), "-6.0 dB");
        assert_eq!(peak_db(0.0), "-inf dB");
    }

    #[test]
    fn pan_reads_left_centre_right() {
        assert_eq!(pan(0.0), "C");
        assert_eq!(pan(-0.6), "L60");
        assert_eq!(pan(0.25), "R25");
        assert_eq!(pan(0.001), "C");
    }

    #[test]
    fn ruler_labels_never_crowd() {
        assert_eq!(ruler_step(100.0, 80.0), 1.0);
        assert_eq!(ruler_step(10.0, 80.0), 10.0);
        assert_eq!(ruler_step(1.0, 80.0), 120.0);
        assert!(ruler_step(0.0001, 80.0) >= 3600.0);
    }
}
