# Development notes

## Checks

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Running the window without a screen or sound card

This is how the window is tested in automation, and how the screenshot in the README was made. It needs Linux with `xvfb` and Mesa's software OpenGL.

```sh
sudo apt install xvfb libgl1-mesa-dri libxkbcommon-x11-0

# A virtual display and software rendering
export LIBGL_ALWAYS_SOFTWARE=1

# Save a picture of the window and exit
RUSTONIC_SCREENSHOT=window.png xvfb-run -a -s "-screen 0 1280x960x24" \
    cargo run -- drums.wav bass.wav
```

Developer variables:

| Variable | Effect |
| --- | --- |
| `RUSTONIC_SCREENSHOT=path.png` | Save a picture of the window once files have loaded, then exit |
| `RUSTONIC_SCREENSHOT_SEEK=4.1` | Move the playhead to this time (in seconds) first |
| `RUSTONIC_SCREENSHOT_PLAY=1` | Start playback before the picture is taken |

### A sound card that does not exist

ALSA can discard audio, which lets the audio thread run for real with no hardware. Put this in `~/.asoundrc` (and remove it afterwards):

```
pcm.!default { type null }
ctl.!default { type null }
```

The null device is not paced to real time: it consumes audio far faster than a sound card. To see meters move at normal speed, write to a pipe and drain it at the right rate:

```
pcm.paced { type file; slave.pcm "null"; file "/tmp/audio.fifo"; format "raw" }
pcm.!default { type plug; slave.pcm "paced" }
```

Create the pipe with `mkfifo /tmp/audio.fifo` and read from it at 192000 bytes per second.

### Sending input

With a virtual display running, `xdotool` can click and type into the window, and `import -window root shot.png` (from ImageMagick) captures it. This was used to check that clicking Play, seeking on the timeline, Space, Home, Mute, dragging faders, Remove, Undo and Redo all work. With a window manager running (for example `openbox`), use `xdotool mousemove --window $WID x y` so that coordinates are relative to the window, and `wmctrl -c Rustonic` to send a real close request. Keyboard shortcuts only arrive if the window has focus (`xdotool windowfocus $WID`). When dragging, pause for a few milliseconds between pointer moves (`sleep 0.08`) or the window sees only the final position.

## Writing code for the window

- Put behaviour in `session.rs` or a pure helper, and test it. Keep `app.rs` to layout and drawing.
- Colours, spacing and fonts come from `theme.rs` and `style.rs`. Do not use literal colours in widgets.
- Every control needs a hover description or an accessible label, a visible keyboard focus ring (egui provides it from the theme), and must not rely on colour alone.

### File dialogs

Open, Save as and Add audio files use the operating system's file dialog (on Linux, through `xdg-desktop-portal`). A virtual display has no portal, so the dialogs return nothing at once and Rustonic shows a message saying so. To test saving and opening in automation, pass a project on the command line and press Ctrl+S: a project that already has a file saves without a dialog.
