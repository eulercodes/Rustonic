//! Level meter behaviour: fast attack, smooth release, and a clip indicator that stays on.

/// How long the clip indicator stays lit after the level reaches full scale, in seconds.
pub const CLIP_HOLD_SECONDS: f64 = 3.0;

const FLOOR_DB: f32 = -60.0;

#[derive(Debug, Default, Clone, Copy)]
pub struct Meter {
    level: f32,
    clip_until: f64,
}

impl Meter {
    /// Feeds the newest peak. `dt` is the time since the last update and `now` is the clock,
    /// both in seconds.
    pub fn update(&mut self, peak: f32, dt: f32, now: f64) {
        // Falls by about 26 dB per second.
        self.level = peak.max(self.level * (-dt * 3.0).exp());
        if self.level < 0.0005 {
            self.level = 0.0;
        }
        if peak >= 1.0 {
            self.clip_until = now + CLIP_HOLD_SECONDS;
        }
    }

    pub fn level(&self) -> f32 {
        self.level
    }

    pub fn is_clipping(&self, now: f64) -> bool {
        now < self.clip_until
    }

    /// Forgets the clip indicator (for example when the user clicks the meter).
    pub fn reset_clip(&mut self) {
        self.clip_until = 0.0;
    }

    pub fn is_active(&self) -> bool {
        self.level > 0.0
    }
}

/// Position of a level on a meter: 0.0 at -60 dB and below, 1.0 at 0 dB and above.
pub fn level_to_fraction(level: f32) -> f32 {
    if level <= 0.0 {
        return 0.0;
    }
    ((20.0 * level.log10() - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attack_is_immediate_and_release_is_gradual() {
        let mut meter = Meter::default();
        meter.update(0.8, 0.016, 0.0);
        assert!((meter.level() - 0.8).abs() < 1e-6);
        meter.update(0.0, 0.1, 0.1);
        assert!(meter.level() < 0.8 && meter.level() > 0.5);
    }

    #[test]
    fn decays_to_exactly_zero() {
        let mut meter = Meter::default();
        meter.update(1.0, 0.016, 0.0);
        for i in 1..400 {
            meter.update(0.0, 0.016, f64::from(i) * 0.016);
        }
        assert_eq!(meter.level(), 0.0);
        assert!(!meter.is_active());
    }

    #[test]
    fn clip_light_stays_on_then_times_out() {
        let mut meter = Meter::default();
        meter.update(1.2, 0.016, 10.0);
        assert!(meter.is_clipping(10.5));
        assert!(meter.is_clipping(12.9));
        assert!(!meter.is_clipping(13.1));
    }

    #[test]
    fn clip_light_can_be_reset() {
        let mut meter = Meter::default();
        meter.update(1.0, 0.016, 0.0);
        meter.reset_clip();
        assert!(!meter.is_clipping(0.1));
    }

    #[test]
    fn meter_scale_is_in_decibels() {
        assert_eq!(level_to_fraction(0.0), 0.0);
        assert!((level_to_fraction(1.0) - 1.0).abs() < 1e-6);
        // -6 dB is at 90% of the way up a -60..0 scale.
        assert!((level_to_fraction(0.501_187) - 0.9).abs() < 0.001);
        assert_eq!(level_to_fraction(2.0), 1.0);
    }
}
