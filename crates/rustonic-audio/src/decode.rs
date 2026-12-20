//! Reads audio files into memory.

use rustonic_engine::AudioBuffer;
use std::fmt;
use std::fs::File;
use std::path::Path;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

#[derive(Debug)]
pub enum DecodeError {
    /// The file could not be opened.
    Io(std::io::Error),
    /// The file is not in a supported format, or it is damaged.
    Unsupported(String),
    /// The file has no audio track.
    NoAudio,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "could not open the file: {e}"),
            Self::Unsupported(why) => write!(
                f,
                "this file could not be read ({why}); supported formats are WAV, FLAC, MP3 and Ogg Vorbis"
            ),
            Self::NoAudio => write!(f, "the file does not contain any audio"),
        }
    }
}

impl std::error::Error for DecodeError {}

impl From<std::io::Error> for DecodeError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

fn unsupported(error: SymphoniaError) -> DecodeError {
    DecodeError::Unsupported(error.to_string())
}

/// Decodes a whole file into interleaved stereo. Mono files are copied to both channels, and
/// files with more than two channels keep their first two.
pub fn load_file(path: &Path) -> Result<AudioBuffer, DecodeError> {
    let file = File::open(path)?;
    let stream = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(extension);
    }

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(unsupported)?;

    let track = format
        .default_track(TrackType::Audio)
        .ok_or(DecodeError::NoAudio)?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or(DecodeError::NoAudio)?;
    let sample_rate = params
        .sample_rate
        .ok_or_else(|| DecodeError::Unsupported("the sample rate is unknown".into()))?;

    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(unsupported)?;

    let mut stereo: Vec<f32> = Vec::new();
    let mut scratch: Vec<f32> = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(SymphoniaError::ResetRequired) => break,
            Err(e) => return Err(unsupported(e)),
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                let channels = decoded.spec().channels().count().max(1);
                scratch.resize(decoded.samples_interleaved(), 0.0);
                decoded.copy_to_slice_interleaved(&mut scratch);
                for frame in scratch.chunks_exact(channels) {
                    let left = frame[0];
                    let right = if channels > 1 { frame[1] } else { left };
                    stereo.push(left);
                    stereo.push(right);
                }
            }
            // A damaged packet is skipped, like most players do.
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => return Err(unsupported(e)),
        }
    }

    if stereo.is_empty() {
        return Err(DecodeError::NoAudio);
    }
    Ok(AudioBuffer::from_interleaved_stereo(sample_rate, stereo))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_wav(path: &Path, channels: u16, rate: u32, frames: usize) {
        let spec = hound::WavSpec {
            channels,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, spec).unwrap();
        for n in 0..frames {
            let value = ((n as f32 * 0.05).sin() * 20_000.0) as i16;
            for c in 0..channels {
                // Make the second channel different so that channel order can be checked.
                writer
                    .write_sample(if c == 0 { value } else { value / 2 })
                    .unwrap();
            }
        }
        writer.finalize().unwrap();
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("rustonic-test-{}-{name}", std::process::id()))
    }

    #[test]
    fn decodes_a_stereo_wav() {
        let path = temp_path("stereo.wav");
        write_wav(&path, 2, 44_100, 1_000);
        let buffer = load_file(&path).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!(buffer.sample_rate(), 44_100);
        assert_eq!(buffer.len_frames(), 1_000);
        // Frame 20: left is the full value, right is half of it.
        let (l, r) = (buffer.samples()[40], buffer.samples()[41]);
        assert!(l.abs() > 0.1 && (l / 2.0 - r).abs() < 0.001, "l={l} r={r}");
    }

    #[test]
    fn mono_is_copied_to_both_channels() {
        let path = temp_path("mono.wav");
        write_wav(&path, 1, 48_000, 500);
        let buffer = load_file(&path).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!(buffer.len_frames(), 500);
        assert!(buffer.samples().chunks_exact(2).all(|f| f[0] == f[1]));
    }

    #[test]
    fn missing_file_is_an_io_error() {
        let result = load_file(Path::new("/no/such/file.wav"));
        assert!(matches!(result, Err(DecodeError::Io(_))));
    }

    #[test]
    fn garbage_is_unsupported_not_a_panic() {
        let path = temp_path("garbage.wav");
        std::fs::write(&path, b"this is not audio at all").unwrap();
        let result = load_file(&path);
        std::fs::remove_file(&path).ok();
        assert!(matches!(result, Err(DecodeError::Unsupported(_))));
    }
}
