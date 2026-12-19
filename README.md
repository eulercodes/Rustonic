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

> **Status: pre-alpha.** There is no window yet. What exists today is the foundation: the engine primitives, the project format with undo and redo, the plugin database reader, and the design system. See the [roadmap](ROADMAP.md) for what comes next. Nothing here is ready for making music, but it is ready for contributors.

## What is working and what is planned

| Area | State |
| --- | --- |
| Transport, tempo and playhead | Working, tested |
| Mixer tracks with gain, constant-power pan and mute | Working, tested |
| Project file (JSON) and undo/redo history | Working, tested |
| Plugin database reader (from [RustonicScanner](https://github.com/eulercodes/RustonicScanner)) | Working, tested |
| Design tokens with WCAG contrast checks | Working, tested |
| Audio device output | Planned, [milestone 1](ROADMAP.md) |
| Session View and Arrangement View | Planned |
| Audio and MIDI clips, automation | Planned |
| CLAP hosting | Planned |
| VST3 hosting | Planned |
| Built-in instruments and effects | Planned |
| Time-stretching (warping) | Planned |

## Plugins

Rustonic hosts plugins. It does not convert them. A `.dll` or `.vst3` built for Windows contains Windows machine code and cannot run on Linux or macOS, so each platform loads its own native plugins.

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
- **Linux:** install a C toolchain. Audio output will need ALSA headers (`libasound2-dev` on Debian and Ubuntu) once device support lands.

## Project layout

```
crates/
  rustonic-engine/        real-time audio engine: transport, mixer
  rustonic-plugin-host/   plugin database and, later, VST3 and CLAP hosting
  rustonic-project/       project format and undo/redo
  rustonic-app/           the desktop application (binary: rustonic)
assets/branding/          logo, banner, social preview, icons
docs/                     architecture, plugin hosting, design system
```

Read [docs/architecture.md](docs/architecture.md) for how the audio thread and the UI thread talk to each other.

## Contributing

Bug reports, ideas and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md), and look for issues labelled `good first issue`. Please follow the [code of conduct](CODE_OF_CONDUCT.md).

To report a security problem, see [SECURITY.md](SECURITY.md).

## License

Rustonic is released under the [MIT License](LICENSE). Copyright 2026 Ehsan Asgharzadeh.
