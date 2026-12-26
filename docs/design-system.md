# Design system

Rustonic's interface is dark, calm and quick to read. The palette comes from the logo: warm orange on charcoal, with a cool light grey. Tokens live in [`assets/design-tokens.json`](../assets/design-tokens.json) and in `crates/rustonic-app/src/theme.rs`. Keep the two in sync.

## Principles

1. **The music comes first.** The interface never blocks audio, and it never moves things around while you play.
2. **Keyboard first, mouse friendly.** Every action has a shortcut and a menu entry. Nothing is reachable only by hovering.
3. **Show state, do not hide it.** Mute, solo, arm, loop and tempo are always visible. Use text and shape as well as colour.
4. **Undo everything.** If it changes the project, it goes through the history.
5. **Direct manipulation.** Drag a clip, drag a fader, double-click to type a value.
6. **Plain words.** Name things by what they do. Errors say what went wrong and what to do next, without apologising. Buttons say what will happen: "Save project", not "Submit".
7. **Respond immediately.** Interface frames stay under 16 ms. Slow work shows progress and can be cancelled.

## Colour

| Token | Hex | Use |
| --- | --- | --- |
| background | `#17191C` | The window |
| surface | `#1F2226` | Panels |
| surfaceRaised | `#272B30` | Menus, popovers, selected rows |
| border | `#3A4046` | Dividers and control outlines |
| text | `#D9DEE2` | Primary text |
| textMuted | `#9AA1A8` | Secondary text |
| accent | `#CE7546` | Playhead, focus, primary action |
| success | `#7BBF8E` | Confirmed, healthy |
| warning | `#E0B04F` | Needs attention |
| danger | `#E26D6D` | Errors, clipping, destructive actions |

### Contrast

Measured as WCAG contrast ratios and enforced by tests in `theme.rs`:

| Colour | on background | on surface | on surfaceRaised |
| --- | --- | --- | --- |
| text | 13.0 | 11.8 | 10.5 |
| textMuted | 6.7 | 6.1 | 5.5 |
| accent | 5.3 | 4.8 | 4.2 |
| success | 8.1 | 7.4 | 6.6 |
| warning | 8.8 | 8.0 | 7.1 |
| danger | 5.6 | 5.1 | 4.5 |

On `surfaceRaised`, use `accent` for shapes, lines and large elements only (3:1 is the requirement there). Use `text` for words.

Never use colour as the only signal. A muted track shows a "M" badge and dims, and a clipping meter shows a marker.

## Type

- **Inter** for the interface.
- **JetBrains Mono** for readouts that must not jump around: tempo, bar and beat position, time, levels.
- Base size 13 px at 100% scale. Sentence case everywhere.

## Space and shape

Spacing steps: 2, 4, 8, 12, 16, 24, 32, 48 px. Controls have a 4 px corner radius and panels 8 px. Keep one radius per level of hierarchy.

## Focus and motion

- A 2 px `accent` ring marks keyboard focus on every interactive element, and it is never removed.
- Motion confirms an action (a panel opening, a clip snapping into place) and lasts 90 to 160 ms.
- Nothing animates on its own except meters and the playhead. Respect the operating system's reduced-motion setting.

## Accessibility checklist

- [ ] Every control reachable and operable by keyboard
- [ ] Focus visible and in a logical order
- [ ] Text contrast at least 4.5:1, large text and shapes at least 3:1
- [ ] Interface scale from 100% to 200% without clipping
- [ ] Meaning never carried by colour alone
- [ ] Controls have accessible names for screen readers where the toolkit allows

## Default shortcuts

Implemented so far: Space, Home, New, Open, Save, Save as, Add audio files, Undo and Redo. The rest are planned.

| Action | Windows and Linux | macOS |
| --- | --- | --- |
| Play and pause | Space | Space |
| Stop and return to start | Home | Home |
| Undo | Ctrl+Z | Cmd+Z |
| Redo | Ctrl+Shift+Z or Ctrl+Y | Cmd+Shift+Z |
| Save | Ctrl+S | Cmd+S |
| Save as | Ctrl+Shift+S | Cmd+Shift+S |
| Open project | Ctrl+O | Cmd+O |
| Add audio files | Ctrl+I | Cmd+I |
| Toggle Session and Arrangement | Tab | Tab |
| New audio track | Ctrl+T | Cmd+T |
| Loop selection | Ctrl+L | Cmd+L |
| Command palette | Ctrl+K | Cmd+K |
