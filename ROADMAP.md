# Roadmap

This is a plan, not a promise. Priorities change as we learn. Tell us what matters to you in an issue or discussion.

## Milestone 0: foundation (done)

- [x] Workspace, CI on three platforms, docs and branding
- [x] Transport and mixer primitives
- [x] Project format and undo/redo
- [x] Plugin database reader
- [x] Design tokens

## Milestone 1: make sound

- [ ] Audio output through `cpal` on a dedicated audio thread
- [ ] Lock-free command queue from the UI thread to the audio thread
- [ ] Play an audio file through a track (decoding with `symphonia`)
- [ ] Window with transport controls and a mixer
- [ ] Device and buffer-size settings

## Milestone 2: sketch and arrange

- [ ] Session View with quantised clip launching
- [ ] Arrangement timeline with audio clips and editing
- [ ] Save and open projects from the interface
- [ ] MIDI input and MIDI clips
- [ ] Automation lanes

## Milestone 3: plugins

- [ ] CLAP hosting (audio effects first, then instruments)
- [ ] Plugin browser backed by RustonicScanner
- [ ] Plugin state saved in projects
- [ ] VST3 hosting
- [ ] Plugin delay compensation

## Milestone 4: instruments and effects

- [ ] Sampler and a basic synthesizer
- [ ] EQ, compressor, delay and reverb
- [ ] Time-stretching and warp markers
- [ ] Export (render) to WAV and FLAC

## Later

- Packaged installers for each platform
- Controller scripts and MIDI mapping
- Scripting or an extension API
