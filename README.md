<p align="center">
  <img src="assets/branding/banner.png" alt="Rustonic: an open-source digital audio workstation, written in Rust" width="100%">
</p>

<p align="center">
  <a href="https://github.com/eulercodes/Rustonic/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/eulercodes/Rustonic/ci.yml?branch=main&label=CI&color=CE7546&labelColor=17191C" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/eulercodes/Rustonic?color=CE7546&labelColor=17191C" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/Rust-1.75%2B-CE7546?labelColor=17191C" alt="Rust 1.75 or newer">
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20Linux%20%7C%20macOS-CE7546?labelColor=17191C" alt="Windows, Linux and macOS">
  <img src="https://img.shields.io/badge/status-pre--alpha-CE7546?labelColor=17191C" alt="Pre-alpha">
</p>

Rustonic is a digital audio workstation for Windows, Linux and macOS. It is written in Rust so the audio engine stays fast and predictable, with no garbage collector pauses and memory safety in every thread. It is built for clip-based live sketching and linear arrangement in one project, and it hosts VST3 and CLAP plugins.

<p align="center">
  <img src="assets/screenshots/window.png" alt="The Rustonic window playing four tracks, with a waveform timeline, a mixer with level meters, and a master meter" width="900">
</p>
<p align="center"><sub>Rustonic playing four tracks. The audio is synthetic demo material.</sub></p>

> **Status: pre-alpha.** Rustonic opens a window where you can drop in audio files, play them on a timeline, and balance them in a mixer with level meters. You can save your work as a project and open it again. You cannot record, edit clips or use plugins yet, so it is not ready for making music. It is ready for contributors. See the [roadmap](ROADMAP.md) for what comes next.

## What is working and what is planned

| Area | State |
| --- | --- |
| Transport, tempo and playhead | Working, tested |
| Mixer tracks with gain, constant-power pan and mute | Working, tested |
| Project file (JSON) and undo/redo history | Working, tested |
| Plugin database reader (from [RustonicScanner](https://github.com/eulercodes/RustonicScanner)) | Working, tested |
| Design tokens with WCAG contrast checks | Working, tested |
| Audio output on a real-time audio thread | Working, tested. Verified on Linux with a virtual device; needs testing on real hardware, and on Windows and macOS |
| Playing WAV, FLAC, MP3 and Ogg Vorbis files | Working, tested |
| Window: transport, tempo, waveform timeline with seeking | Working. Tested on Linux; Windows and macOS builds pass CI but have not been run by hand |
| Mixer: volume, pan, mute and level meters for every track | Working, tested |
| Saving and opening projects (`.rustonic` files), with unsaved-changes protection | Working, tested. Audio paths are stored relative to the project, so a project folder can be moved or shared |
| Adding audio files by drag and drop, a file dialog, or the command line | Command line tested. Drag and drop and the file dialogs are implemented but not yet tested on every system |
| Choosing the output device and buffer size | Planned. The default device is used |
| Undo and redo for volume, pan, mute, tempo, and adding or removing tracks | Working, tested. A whole fader drag is one step |
| Session View and Arrangement View | Planned |
| Audio and MIDI clips, automation | Planned |
| CLAP hosting | Planned |
| VST3 hosting | Planned |
| Built-in instruments and effects | Planned |
| Time-stretching (warping) | Planned |

## Try it

```sh
cargo run --release                            # open the window, then drop audio files onto it
cargo run --release -- song.flac drums.wav     # open the window with these files
cargo run --release -- mysong.rustonic         # open a saved project
```

The same engine is available without a window:

```sh
cargo run --release -- devices                 # list output devices
cargo run --release -- tone                    # 2 seconds of 440 Hz
cargo run --release -- play song.flac          # play a file with a level meter
cargo run --release -- render in.wav out.wav   # mix to a file, no sound card needed
```

### Keyboard

| Key | Action |
| --- | --- |
| Space | Play and pause |
| Home | Stop and return to the start |
| Ctrl+N (Cmd+N) | New project |
| Ctrl+O (Cmd+O) | Open project |
| Ctrl+S (Cmd+S) | Save |
| Ctrl+Shift+S (Cmd+Shift+S) | Save as |
| Ctrl+I (Cmd+I) | Add audio files |
| Ctrl+Z (Cmd+Z) | Undo |
| Ctrl+Shift+Z or Ctrl+Y (Cmd+Shift+Z) | Redo |

Rustonic asks before you lose unsaved changes, and shows `*` in the window title while there are any. Project files are plain JSON; see [docs/project-format.md](docs/project-format.md). Every change to the mixer, the tempo and the track list can be undone, and the Undo and Redo buttons say what they will undo. Use the Remove button under a track to take it out. Double-click a fader to reset it to 0 dB, and a pan control to centre it. Click anywhere on the ruler or a track to move the playhead.

## Plugins

Rustonic hosts plugins. It does not convert them. A `.dll` or `.vst3` built for Windows contains Windows machine code and cannot run on Linux or macOS. To make sure the app is useful everywhere anyway, Rustonic will ship its own instruments and effects, written in Rust, that behave the same on every system, and will host native plugins on top of that. The full plan is in [docs/plugin-strategy.md](docs/plugin-strategy.md).

- **VST3 and CLAP** are supported targets. A `.vst3` is often a whole folder with the library, resources and `moduleinfo.json` inside. Rustonic uses [RustonicScanner](https://github.com/eulercodes/RustonicScanner) to understand that layout.
- **VST2** (plain `.dll` plugins from the old SDK) is not supported. Steinberg ended VST2 licensing, so it cannot be distributed in an open-source project.
- Every plugin is scanned in a separate process, so a plugin that crashes while loading cannot take Rustonic down.

More in [docs/plugin-hosting.md](docs/plugin-hosting.md).

## Build from source

You need [Rust](https://rustup.rs) 1.75 or newer.

```sh
git clone https://github.com/eulercodes/Rustonic.git
cd Rustonic
cargo build --release
cargo test --workspace
cargo run --release
```

Platform notes:

- **Windows:** install the "Desktop development with C++" workload from Visual Studio Build Tools.
- **macOS:** install the Xcode command line tools with `xcode-select --install`.
- **Linux:** the window needs a desktop session with OpenGL (X11 or Wayland). To build, install a C toolchain, `pkg-config` and the ALSA headers: `sudo apt install build-essential pkg-config libasound2-dev` on Debian and Ubuntu, or `sudo dnf install alsa-lib-devel` on Fedora.

## Project layout

```
crates/
  rustonic-engine/        real-time audio engine: transport, mixer, thread bridge
  rustonic-audio/         audio device output and file decoding
  rustonic-plugin-host/   plugin database and, later, VST3 and CLAP hosting
  rustonic-project/       project format and undo/redo
  rustonic-app/           the desktop application (binary: rustonic)
assets/branding/          logo, banner, social preview, icons
assets/fonts/             Inter and JetBrains Mono (SIL Open Font License)
assets/screenshots/       screenshots used in this README
docs/                     architecture, plugin hosting, design system
```

Read [docs/architecture.md](docs/architecture.md) for how the audio thread and the UI thread talk to each other.

## Contributing

Bug reports, ideas and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md), and look for issues labelled `good first issue`. Please follow the [code of conduct](CODE_OF_CONDUCT.md).

To report a security problem, see [SECURITY.md](SECURITY.md).

## Credits

The interface uses [Inter](https://github.com/rsms/inter) and [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), both under the SIL Open Font License. The window is built with [egui](https://github.com/emilk/egui), audio output uses [cpal](https://github.com/RustAudio/cpal), and decoding uses [Symphonia](https://github.com/pdeljanov/Symphonia).

## License

Rustonic is released under the [MIT License](LICENSE). Copyright 2026 Ehsan Asgharzadeh.
