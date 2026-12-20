// The design tokens are not used by a window yet.
#[allow(dead_code)]
mod theme;

use rustonic_audio::{list_output_devices, load_file, write_wav, AudioOutput};
use rustonic_engine::{channel, AudioBuffer, Command, EngineHandle};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

const USAGE: &str = "\
Rustonic {version}

The window is under construction. Until then, these commands exercise the audio engine:

  rustonic devices                      list audio output devices
  rustonic tone                         play a 440 Hz test tone for 2 seconds
  rustonic play <file>                  play a WAV, FLAC, MP3 or Ogg Vorbis file
  rustonic render <input> <output.wav>  mix a file to a WAV file without a sound card
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["devices"] => devices(),
        ["tone"] => tone(),
        ["play", file] => play(Path::new(file)),
        ["render", input, output] => render(Path::new(input), Path::new(output)),
        _ => {
            print!("{}", USAGE.replace("{version}", env!("CARGO_PKG_VERSION")));
            return ExitCode::SUCCESS;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn devices() -> Result<(), String> {
    let names = list_output_devices();
    if names.is_empty() {
        return Err("no audio output devices were found".into());
    }
    for name in names {
        println!("{name}");
    }
    Ok(())
}

fn tone() -> Result<(), String> {
    let (output, mut handle) = AudioOutput::start().map_err(|e| e.to_string())?;
    announce(&output);
    let tone = AudioBuffer::sine(output.sample_rate(), 440.0, 2.0, 0.25);
    start_clip(&mut handle, tone)?;
    wait_until_finished(&mut handle, 2.0);
    Ok(())
}

fn play(path: &Path) -> Result<(), String> {
    let (output, mut handle) = AudioOutput::start().map_err(|e| e.to_string())?;
    announce(&output);
    let file = load_file(path).map_err(|e| e.to_string())?;
    let clip = file.resampled(output.sample_rate());
    let seconds = clip.duration_seconds();
    println!("Playing {} ({seconds:.1} s)", path.display());
    start_clip(&mut handle, clip)?;
    wait_until_finished(&mut handle, seconds);
    Ok(())
}

/// Mixes a file through the engine into a WAV file, as fast as the machine can.
fn render(input: &Path, output: &Path) -> Result<(), String> {
    let source = load_file(input).map_err(|e| e.to_string())?;
    let rate = source.sample_rate();
    let (mut handle, mut core) = channel(f64::from(rate));
    start_clip(&mut handle, source.clone())?;

    const BLOCK_FRAMES: usize = 512;
    let total_frames = source.len_frames();
    let mut samples = Vec::with_capacity(total_frames * 2);
    let mut block = vec![0.0_f32; BLOCK_FRAMES * 2];
    while (handle.shared().position_samples() as usize) < total_frames {
        core.process(&mut block);
        samples.extend_from_slice(&block);
    }
    samples.truncate(total_frames * 2);

    write_wav(output, &AudioBuffer::from_interleaved_stereo(rate, samples))?;
    println!(
        "Wrote {} ({:.1} s)",
        output.display(),
        source.duration_seconds()
    );
    Ok(())
}

fn announce(output: &AudioOutput) {
    println!(
        "Output: {} ({} Hz, {} channels)",
        output.device_name(),
        output.sample_rate(),
        output.channels()
    );
}

fn start_clip(handle: &mut EngineHandle, clip: AudioBuffer) -> Result<(), String> {
    let busy = || "the audio engine is busy; try again".to_string();
    handle.send(Command::AddTrack).map_err(|_| busy())?;
    handle
        .send(Command::SetClip {
            track: 0,
            clip: Some(Arc::new(clip)),
        })
        .map_err(|_| busy())?;
    handle.send(Command::Play).map_err(|_| busy())
}

/// Shows a level meter until the clip has played out. Press Ctrl+C to quit early.
fn wait_until_finished(handle: &mut EngineHandle, seconds: f64) {
    let shared = Arc::clone(handle.shared());
    let started = std::time::Instant::now();
    // Allow a little extra time for the device to start.
    while started.elapsed().as_secs_f64() < seconds + 0.3 {
        let (left, right) = shared.peaks();
        print!("\r  L {}  R {}  ", meter(left), meter(right));
        let _ = std::io::Write::flush(&mut std::io::stdout());
        handle.collect_garbage();
        std::thread::sleep(Duration::from_millis(50));
    }
    println!();
}

fn meter(level: f32) -> String {
    const WIDTH: usize = 20;
    let filled = ((level.clamp(0.0, 1.0)) * WIDTH as f32).round() as usize;
    format!("{}{}", "#".repeat(filled), "-".repeat(WIDTH - filled))
}
