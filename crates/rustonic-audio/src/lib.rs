//! Audio device output and audio file decoding for Rustonic.
//!
//! * [`decode::load_file`] reads WAV, FLAC, MP3 and Ogg Vorbis files into an
//!   [`AudioBuffer`](rustonic_engine::AudioBuffer). Call it on a loader thread, never on the
//!   audio thread.
//! * [`output::AudioOutput::start`] opens the default output device and runs the engine's
//!   [`AudioCore`](rustonic_engine::AudioCore) in the device callback.

pub mod decode;
pub mod export;
pub mod output;

pub use decode::{load_file, DecodeError};
pub use export::write_wav;
pub use output::{list_output_devices, AudioOutput, OutputError};
