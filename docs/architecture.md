# Architecture

Rustonic is split into crates so the real-time engine stays small, testable and free of UI concerns.

```
 UI thread                         Audio thread (real time)
 ---------                         ------------------------
 rustonic-app                      rustonic-engine
   edits Project  ── commands ──▶    applies commands between blocks
   draws meters   ◀── telemetry ──   renders one block per callback
                                     runs AudioProcessor chain
 Loader threads
 --------------
 decode audio files, then hand over finished buffers (Arc) to the audio thread
```

## Crates

| Crate | Responsibility |
| --- | --- |
| `rustonic-engine` | Transport, mixer, the render loop, and the bridge between the control thread and the audio thread. No I/O, no allocation while rendering. |
| `rustonic-audio` | Output through the sound card (`cpal`) and file decoding (`symphonia`). The only crate that touches hardware. |
| `rustonic-plugin-host` | The `AudioProcessor` trait, the plugin database, and later CLAP and VST3 hosting. |
| `rustonic-project` | Project model, JSON save format, and the command-based undo/redo history. |
| `rustonic-app` | The window, input handling and design system. Owns the threads. |

## The audio thread contract

The audio callback has a few milliseconds to finish. Missing the deadline is audible as a click or dropout. So on the audio thread:

1. **No allocation or deallocation.** Buffers are created up front or on other threads.
2. **No locks.** Use lock-free queues (`rtrb` or similar) and atomics.
3. **No I/O.** Files are decoded on loader threads.
4. **No panics.** Return silence on bad input rather than unwinding.

Freed memory that the audio thread no longer needs is sent back to another thread to be dropped (for example with `basedrop`).

## How the two threads talk

`rustonic_engine::channel(sample_rate)` returns two halves:

- `EngineHandle` stays on the control thread. `send(Command)` pushes onto a lock-free single-producer queue (`rtrb`), and it returns the command if the queue is full, so the caller decides what to do.
- `AudioCore` moves into the device callback. `process(&mut [f32])` first applies every queued command, then renders one block.

Coming back the other way:

- **Playhead and meters** are atomics in `SharedState`. The interface reads them whenever it draws.
- **Memory** is returned through a second queue. When a clip is replaced, the audio thread hands the old `Arc` back instead of dropping it, and the control thread calls `collect_garbage()` regularly to free it. If that queue ever fills up, the clip is dropped on the audio thread, which can allocate; keep `collect_garbage()` in the interface loop.
- **Tracks** are limited to `MAX_TRACKS` (64) so the audio thread can add one without growing a vector.

Clips are decoded and resampled on the control thread, then shared as `Arc<AudioBuffer>`.

## The window

The window lives in `rustonic-app/src/gui/`. The rule is that logic and drawing are separate, so behaviour can be tested without a screen.

| Module | Role |
| --- | --- |
| `session.rs` | What the window edits: the `Project`, its undo history and the decoded clips. Sends every change to the audio thread through an `EngineHandle`. No drawing code, so it is unit tested. Can be attached to a new engine later (for example after a device change) and resends everything. |
| `files.rs` | Project files in the window: New, Open and Save, the "save changes?" dialog, the File and Edit menus, and the window title. File dialogs run on the interface thread, and the pure helpers are unit tested. |
| `loader.rs` | Decodes files on background threads, converts them to the engine's sample rate, and builds waveform overviews. Results are returned in request order. |
| `waveform.rs`, `meter.rs`, `format.rs` | Pure helpers: waveform overviews, meter ballistics, text for readouts. |
| `style.rs` | Applies the design tokens, fonts and focus ring to egui. |
| `widgets.rs` | Custom controls: transport icons and level meters. |
| `app.rs` | The window itself: transport bar, timeline, mixer. Reads meters and the playhead from atomics each frame, and sends commands for every edit. |

The window repaints about 60 times a second while audio plays or a meter is moving, and goes idle otherwise.

## Undo and redo

Every user-visible change to the project is an `Edit` (in `rustonic-project`): a plain value that stores both the old and the new setting, such as `Gain { track, old, new }` or `RemoveTrack { index, track }`. An edit knows how to apply and revert itself, so undo needs no other bookkeeping.

`History` keeps the undo and redo stacks. Edits to the same value of the same track that arrive within 0.6 seconds of each other are merged into one step, which is what makes a whole fader drag a single undo. A drag that ends where it began leaves nothing to undo, and a new edit clears the redo stack.

Whether there are unsaved changes is decided by comparing the project with a snapshot taken when it was last saved or opened, not by counting edits. That is why undoing back to the saved state makes the `*` in the title go away. Opening a project replaces the engine's contents, clears the history, and releases decoded clips the new project does not use. Audio for an opened project loads in the background and is attached to its tracks as it arrives, so a project opens at once even with long files.

The window never changes the project directly. `Session::edit` applies the edit to the `Project`, records it, and sends the matching command to the audio thread. `undo` and `redo` do the same in the other direction, so the project and the engine cannot disagree. Removing a track hands its clip back to the control thread like any other retired clip, and `Session` keeps decoded clips by file path so that undoing a removal does not decode the file again.

## Testing

- Engine and project logic are plain functions over data, so they are unit tested without audio hardware.
- Rendering is deterministic: the same inputs give the same samples. This allows offline render tests.
- Design tokens are tested for WCAG contrast.

## Decisions still open

- GUI toolkit: `egui` for speed of prototyping, or a custom `wgpu` renderer for the timeline. Open a discussion if you have an opinion.
- Time-stretching: bind to an existing library (Rubber Band or Signalsmith Stretch) or write our own.
