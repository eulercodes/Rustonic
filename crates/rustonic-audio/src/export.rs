//! Writes audio to disk.

use rustonic_engine::AudioBuffer;
use std::path::Path;

/// Writes `buffer` as a 32-bit float stereo WAV file.
pub fn write_wav(path: &Path, buffer: &AudioBuffer) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: buffer.sample_rate(),
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(path, spec).map_err(|e| e.to_string())?;
    for sample in buffer.samples() {
        writer.write_sample(*sample).map_err(|e| e.to_string())?;
    }
    writer.finalize().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::load_file;

    #[test]
    fn written_files_read_back_identically() {
        let path = std::env::temp_dir().join(format!("rustonic-export-{}.wav", std::process::id()));
        let original = AudioBuffer::sine(48_000, 440.0, 0.1, 0.5);
        write_wav(&path, &original).unwrap();
        let loaded = load_file(&path).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!(loaded.sample_rate(), 48_000);
        assert_eq!(loaded.len_frames(), original.len_frames());
        let worst = original
            .samples()
            .iter()
            .zip(loaded.samples())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(worst < 1e-6, "worst difference {worst}");
    }
}
