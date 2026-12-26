# Project file format

Rustonic projects are plain JSON files with the extension `.rustonic`. You can read them, diff them, and keep them in version control.

```json
{
  "format_version": 1,
  "name": "song",
  "tempo_bpm": 96.0,
  "tracks": [
    {
      "name": "Drums",
      "gain_db": -3.0,
      "pan": 0.0,
      "muted": false,
      "clip_path": "audio/Drums.wav"
    },
    {
      "name": "Bass",
      "gain_db": 0.0,
      "pan": -0.3,
      "muted": true,
      "clip_path": "audio/Bass.wav"
    }
  ]
}
```

## Fields

| Field | Meaning |
| --- | --- |
| `format_version` | Version of this format. Currently 1. A file with a higher number is refused with a message to update Rustonic. |
| `name` | The project name. It always follows the file name when a project is saved or opened. |
| `tempo_bpm` | Tempo, 20 to 999. |
| `tracks` | The tracks in order, at most 64. |
| `tracks[].name` | The track name. |
| `tracks[].gain_db` | Volume in decibels, -60 to +6. -60 is silent. |
| `tracks[].pan` | -1.0 is hard left, 0.0 is centre, 1.0 is hard right. |
| `tracks[].muted` | Whether the track is muted. |
| `tracks[].clip_path` | The audio file the track plays. Optional. |

The audio itself is not stored in the project. The project remembers where each file is.

## Audio paths

When you save, a path is written **relative to the project file** if the audio is in the same folder tree, such as `audio/kick.wav` or `../samples/kick.wav`. Relative paths always use `/`, on every system. That means you can move or share the project folder together with its audio and everything is still found.

A path stays **absolute** when a relative one would be fragile: the audio is on another drive, or the two locations share nothing but the root of the file system.

When you open a project, relative paths are resolved against the folder that holds the project file.

## What happens with bad files

Rustonic treats a project file as untrusted input.

| Problem | What Rustonic does |
| --- | --- |
| Not valid JSON, or the wrong shape | Refuses it with a plain message. |
| `format_version` newer than this version reads | Refuses it and says to update Rustonic. |
| More than 64 tracks | Refuses it. |
| A file larger than 16 MiB | Refuses it without reading it. |
| Gain, pan or tempo out of range | Brings the value back into range. |
| An audio file that is missing | Opens the project anyway. The track is kept with its path, marked "Audio file not found", and a message lists the missing files. Put the file back and open the project again. |

## Saving safely

A project is written to a temporary file first and then renamed over the old one. A crash or a full disk while saving leaves the previous version untouched.

## Changing the format

Add fields with `#[serde(default)]` so that older files still load. Raise `FORMAT_VERSION` only for changes that older versions cannot read, and add a test that loads a file in the old format.
