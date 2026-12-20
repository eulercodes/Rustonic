# Plugin strategy: one app that makes music on every platform

Goal: a person on Windows, Linux or macOS can install Rustonic and make music with real instruments and effects on day one, and can bring their own plugins.

## The constraint

A plugin is native machine code for one operating system and one CPU. A Windows `.dll` or `.vst3` cannot be converted into a Linux or macOS plugin, and it cannot be "rewritten" without its source code. Recreating a commercial plugin by copying how it works is not something Rustonic will do, and code under an incompatible licence cannot be copied into an MIT project.

So "works on every machine" has to come from three layers, each covering what the one before cannot.

## Layer 1: built-in devices (the baseline that always works)

Instruments and effects written in Rust against Rustonic's own `AudioProcessor` trait. They run the same on every platform, with no installation and no scanning.

| Kind | First set |
| --- | --- |
| Instruments | Sampler, subtractive synthesizer, drum machine |
| Effects | EQ, compressor, delay, reverb, filter, saturation |

Rules for writing them:

- Write from public algorithms (for example the RBJ biquad cookbook) or port code that is under MIT, BSD, Apache-2.0, ISC or similar. Do not copy GPL code. Airwindows is MIT and is a good source of effect ideas.
- Keep the DSP in a plain library crate with no UI, so it can also be built as a CLAP or VST3 plugin (with `nih-plug`) and used in other DAWs. That is optional, but it gives the project reach.

This layer is where "rewrite the plugins" belongs: we rewrite the *essentials* ourselves, and every user has them.

## Layer 2: hosting native plugins

Rustonic loads plugins built for the platform and CPU it is running on.

1. **CLAP first.** It is open, has a small C API, and is straightforward to host.
2. **VST3 second.** It has the largest catalogue. The SDK is MIT licensed in current versions; check Steinberg's terms before each release.

Many open-source plugins publish builds for all three systems, for example Surge XT, Dexed, Cardinal and the LSP plugins. Check each project's current release for the formats and platforms it ships. Commercial vendors vary: most ship Windows and macOS, fewer ship Linux.

VST2 is not supported, because the SDK can no longer be licensed.

## Layer 3: bridging plugins built for another system

For plugins that exist only for a different platform or CPU, a separate helper process can load the plugin and exchange audio and events with Rustonic through shared memory. Running the plugin out of process also keeps a plugin crash from taking down the project.

| Case | Plan |
| --- | --- |
| macOS on Apple Silicon, plugin built for Intel | A bridge process running as x86_64 under Rosetta. Realistic, and the first bridge to build. |
| Linux, plugin built for Windows | A helper process under Wine, in the style of yabridge. Large and fragile. Left to a separate project, possibly community-led. |
| macOS, plugin built for Windows | Not planned. Wine on macOS is not reliable enough to build a product on. |
| Windows, plugin built for Linux or macOS | Not planned. |

Bridges are an optional layer. Rustonic must be fully usable without them.

## Telling the user what will and will not work

Most plugin frustration is a silent failure. [RustonicScanner](https://github.com/eulercodes/RustonicScanner) will report these cases with a plain explanation:

- A `.vst3` bundle that contains only a Windows build, found on Linux or macOS: "This plugin only includes a Windows build."
- A bundle built for a different CPU: "This plugin is built for Intel (x86_64) and this Mac needs Apple Silicon (arm64), or the bridge."
- A plain VST2 `.dll`: "VST2 plugins are not supported."

The plugin browser will group these under "Not compatible with this computer" with the reason, instead of hiding them.

## Order of work

1. Built-in sampler and a few effects (milestone 2)
2. CLAP hosting (milestone 3)
3. Platform and CPU hints in the scanner (milestone 3)
4. VST3 hosting (milestone 3)
5. Rosetta bridge on macOS (after 1.0 planning)
6. Wine bridge on Linux (separate project, only if there is demand and help)
