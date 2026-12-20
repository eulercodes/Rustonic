# Plugin hosting

This page covers formats and the scanner. For the plan that makes Rustonic usable on every platform, including built-in devices and bridging, read [plugin-strategy.md](plugin-strategy.md).

## Formats

| Format | Support | Notes |
| --- | --- | --- |
| CLAP | Planned first | Open and simple to host. |
| VST3 | Planned | The SDK is MIT licensed in current versions. Check Steinberg's terms before each release. |
| VST2 | Not supported | The SDK is no longer licensed by Steinberg and cannot be redistributed. |
| AU, LV2 | Not planned yet | Open an issue if you want to help. |

## Why plugins are not converted

A plugin binary is native machine code for one operating system and CPU. A Windows `.dll` cannot be turned into a Linux `.so` or a macOS bundle without the source code. Running Windows plugins on Linux is possible with Wine-based bridges, but that is a separate and fragile project, and not part of Rustonic.

## What a plugin looks like on disk

Many plugins are folders, not single files.

| Platform | VST3 | CLAP |
| --- | --- | --- |
| Windows | `Name.vst3` file, or `Name.vst3\Contents\x86_64-win\Name.vst3` inside a folder | `Name.clap` file |
| macOS | `Name.vst3/Contents/MacOS/Name` | `Name.clap/Contents/MacOS/Name` |
| Linux | `Name.vst3/Contents/x86_64-linux/Name.so` | `Name.clap` file |

The rest of the folder holds resources, presets and `moduleinfo.json`. The scanner understands this layout so that you can point Rustonic at a folder and get the plugins inside.

## Default search locations

| Platform | Folders |
| --- | --- |
| Windows | `%COMMONPROGRAMFILES%\VST3`, `%LOCALAPPDATA%\Programs\Common\VST3`, and the same under `CLAP` |
| macOS | `/Library/Audio/Plug-Ins/VST3` and `CLAP`, and the same under `~/Library` |
| Linux | `~/.vst3`, `/usr/lib/vst3`, `/usr/local/lib/vst3`, and `~/.clap`, `/usr/lib/clap`, `/usr/local/lib/clap` |

## Scanning

Loading an unknown plugin runs its code, and plugins sometimes crash or hang. Scanning therefore happens in [RustonicScanner](https://github.com/eulercodes/RustonicScanner), which probes each plugin in its own child process with a timeout. Rustonic only reads the resulting `plugins.json`.

```sh
rustonic-scanner scan
```

The database lives in:

- Windows: `%APPDATA%\Rustonic\plugins.json`
- macOS: `~/Library/Application Support/Rustonic/plugins.json`
- Linux: `$XDG_DATA_HOME/rustonic/plugins.json` (usually `~/.local/share/rustonic/plugins.json`)

## Database format (schema 1)

```json
{
  "schema_version": 1,
  "scanner_version": "0.1.0",
  "scanned_at_unix": 1766000000,
  "plugins": [
    {
      "name": "Example EQ",
      "vendor": "Example Audio",
      "version": "1.2.0",
      "format": "vst3",
      "path": "C:\\Program Files\\Common Files\\VST3\\Example EQ.vst3",
      "binary": "C:\\Program Files\\Common Files\\VST3\\Example EQ.vst3\\Contents\\x86_64-win\\Example EQ.vst3",
      "unique_id": "ABCDEF0123456789ABCDEF0123456789",
      "category": "Fx|EQ",
      "status": "ok",
      "message": null,
      "modified_unix": 1765000000,
      "size": 4821504
    }
  ]
}
```

`status` is one of `ok`, `load_failed`, `missing_entry_point`, `crashed` or `timed_out`. Rustonic offers only plugins with status `ok`.
