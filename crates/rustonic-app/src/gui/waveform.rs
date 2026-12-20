//! Waveform overview data for drawing clips.

use rustonic_engine::AudioBuffer;

/// How many (min, max) buckets are kept per clip. Drawing samples these down to the pixel width.
pub const OVERVIEW_BUCKETS: usize = 4096;

/// Minimum and maximum of the mono mix of `buffer` in each of up to `buckets` equal parts.
pub fn overview(buffer: &AudioBuffer, buckets: usize) -> Vec<(f32, f32)> {
    let frames = buffer.len_frames();
    if frames == 0 || buckets == 0 {
        return Vec::new();
    }
    let buckets = buckets.min(frames);
    let samples = buffer.samples();
    (0..buckets)
        .map(|b| {
            let start = b * frames / buckets;
            let end = ((b + 1) * frames / buckets).max(start + 1);
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for frame in start..end {
                let mono = (samples[frame * 2] + samples[frame * 2 + 1]) * 0.5;
                low = low.min(mono);
                high = high.max(mono);
            }
            (low, high)
        })
        .collect()
}

/// The (min, max) across the buckets that cover `fraction_start..fraction_end` of the clip,
/// where both fractions are between 0 and 1. Returns `None` outside the clip.
pub fn range(
    overview: &[(f32, f32)],
    fraction_start: f32,
    fraction_end: f32,
) -> Option<(f32, f32)> {
    if overview.is_empty() || fraction_start >= 1.0 || fraction_end <= 0.0 {
        return None;
    }
    let len = overview.len();
    let first = (fraction_start.max(0.0) * len as f32) as usize;
    let last = ((fraction_end.min(1.0) * len as f32).ceil() as usize).clamp(first + 1, len);
    let first = first.min(len - 1);
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for &(l, h) in &overview[first..last] {
        low = low.min(l);
        high = high.max(h);
    }
    Some((low, high))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overview_finds_the_loudest_part() {
        // Silence, then a burst, then silence.
        let mut samples = vec![0.0_f32; 2_000];
        for s in &mut samples[1_000..1_200] {
            *s = 0.8;
        }
        let buffer = AudioBuffer::from_interleaved_stereo(48_000, samples);
        let o = overview(&buffer, 10);
        assert_eq!(o.len(), 10);
        assert_eq!(o[0], (0.0, 0.0));
        assert!((o[5].1 - 0.8).abs() < 1e-6);
    }

    #[test]
    fn overview_never_has_more_buckets_than_frames() {
        let buffer = AudioBuffer::from_interleaved_stereo(48_000, vec![0.1; 8]);
        assert_eq!(overview(&buffer, 4096).len(), 4);
    }

    #[test]
    fn empty_buffer_has_no_overview() {
        let buffer = AudioBuffer::from_interleaved_stereo(48_000, Vec::new());
        assert!(overview(&buffer, 100).is_empty());
    }

    #[test]
    fn range_combines_buckets_and_respects_the_clip_end() {
        let o = vec![(-0.1, 0.1), (-0.5, 0.4), (-0.2, 0.2), (0.0, 0.0)];
        assert_eq!(range(&o, 0.0, 1.0), Some((-0.5, 0.4)));
        assert_eq!(range(&o, 0.5, 0.75), Some((-0.2, 0.2)));
        assert_eq!(range(&o, 1.0, 1.2), None);
        assert_eq!(range(&o, -0.5, 0.0), None);
    }
}
