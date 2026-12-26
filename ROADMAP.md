# Roadmap

This is a plan, not a promise. Priorities change as we learn. Tell us what matters to you in an issue or discussion.

How plugins will work on every platform is explained in [docs/plugin-strategy.md](docs/plugin-strategy.md).

## Milestone 0: foundation (done)

- [x] Workspace, CI on three platforms, docs and branding
- [x] Transport and mixer primitives
- [x] Project format and undo/redo
- [x] Plugin database reader
- [x] Design tokens

## Milestone 1: make sound

- [x] Audio output through `cpal`, with the engine running in the device callback
- [x] Lock-free command queue from the control thread to the audio thread
- [x] Playhead and level meters shared back through atomics
- [x] Play WAV, FLAC, MP3 and Ogg Vorbis files (decoding with `symphonia`)
- [x] Offline render to WAV
- [x] Window with transport, tempo, a waveform timeline with seeking, and a mixer with meters
- [x] Add files by command line, drag and drop, or a file dialog
- [ ] Device and buffer-size settings
- [ ] Test on real hardware on all three systems (so far verified with virtual devices on Linux)

## Milestone 2: sketch, arrange and built-in devices

- [x] Undo and redo for mixer, tempo and track edits
- [ ] Undo and redo for timeline edits (once clips can be moved)
- [ ] Session View with quantised clip launching
- [ ] Arrangement timeline with audio clips and editing
- [x] Save and open projects from the interface
- [ ] Locate a missing audio file from the interface
- [ ] Recent projects
- [ ] Autosave and crash recovery
- [ ] Collect audio files into the project folder
- [ ] Built-in sampler and subtractive synthesizer
- [ ] Built-in EQ, compressor, delay and reverb
- [ ] MIDI input and MIDI clips
- [ ] Automation lanes

## Milestone 3: plugins

- [ ] CLAP hosting (effects first, then instruments)
- [ ] Plugin browser backed by RustonicScanner, with "not compatible with this computer" reasons
- [ ] Scanner: detect bundles built for another platform or CPU, and VST2 files
- [ ] Plugin state saved in projects
- [ ] VST3 hosting
- [ ] Plugin delay compensation

## Milestone 4: polish

- [ ] Time-stretching and warp markers
- [ ] Export (render) to FLAC
- [ ] Higher-quality resampling
- [ ] Packaged installers for each platform

## Later

- Rosetta bridge for Intel plugins on Apple Silicon
- Controller scripts and MIDI mapping
- Scripting or an extension API
- Wine bridge on Linux, as a separate project
