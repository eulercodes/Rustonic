# Changelog

All notable changes are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

## [0.7.0] - 2026-12-20

### Added

- A window with transport and tempo controls, a waveform timeline with seeking, and a mixer with volume, pan, mute and level meters for every track.
- Adding audio files by drag and drop, a file dialog (Ctrl/Cmd+O), or the command line.
- Per-track level metering in the audio engine.
- Fonts: Inter and JetBrains Mono, under the SIL Open Font License.
- Development guide for running and testing the window without a screen or sound card.

### Fixed

- Several files added at once now become tracks in the order they were given.

## [0.2.0] - 2026-12-20

### Added

- Audio output through the default device (`rustonic-audio`), including mono, stereo and surround devices and the common sample formats.
- Real-time bridge between the control and audio threads: a lock-free command queue, a return queue so memory is freed off the audio thread, and playhead and level meters shared through atomics.
- Clips: tracks play decoded audio. WAV, FLAC, MP3 and Ogg Vorbis files can be loaded.
- Command-line tools: `rustonic devices`, `tone`, `play <file>` and `render <input> <output.wav>`.
- Plugin strategy document describing how plugins will work on every platform.
- Cargo workspace with `rustonic-engine`, `rustonic-plugin-host`, `rustonic-project` and `rustonic-app`.
- Transport with tempo, playhead and seeking, and mixer tracks with gain, constant-power pan and mute.
- Project format (JSON) with command-based undo and redo.
- Plugin database reader for files written by RustonicScanner.
- Design tokens with automated WCAG contrast tests.
- Branding: logo, banner, social preview and icons.
- Documentation, issue and pull request templates, and CI on Windows, Linux and macOS.
