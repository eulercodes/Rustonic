# Contributing to Rustonic

Thanks for helping. This guide covers how to set up, what we expect from a change, and how to get it merged.

## Set up

1. Install [Rust](https://rustup.rs) 1.75 or newer.
2. Fork the repository and clone your fork.
3. On Linux, install the audio headers: `sudo apt install pkg-config libasound2-dev` (Debian and Ubuntu).
4. Run `cargo test --workspace` to confirm everything passes before you change anything.

## Before you open a pull request

Run these three commands. CI runs the same ones on Windows, Linux and macOS.

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

See [docs/development.md](docs/development.md) for running and testing the window without a screen or a sound card.

## What makes a good change

- **One purpose per pull request.** Small changes get reviewed faster.
- **Tests for behaviour.** If you fix a bug, add a test that fails without the fix.
- **Update the docs.** If a change affects users, update `README.md`, the relevant file in `docs/`, and `CHANGELOG.md` under "Unreleased".
- **Explain why** in the pull request description, not only what changed.

## Audio thread rules

Code that runs on the audio thread (anything called from `Engine::render` or `AudioProcessor::process`) must not:

- allocate or free memory,
- lock a mutex or wait on anything,
- read or write files, or print,
- panic.

If you are unsure whether code runs on the audio thread, ask in the pull request. [docs/architecture.md](docs/architecture.md) explains the threading model.

## Commit messages

Use the imperative mood and keep the first line under 72 characters: "Add constant-power pan law", not "Added" or "Adds". Conventional Commit prefixes are welcome but not required.

## Interface changes

User interface work follows [docs/design-system.md](docs/design-system.md). Include a screenshot in the pull request, and check that everything can be reached with the keyboard.

## Reporting bugs and proposing features

Use the issue templates. For bugs, include your operating system, audio device, Rustonic version and the steps to reproduce. For crashes caused by a plugin, include the plugin name, vendor, version and format.

## Licensing

By contributing you agree that your work is released under the [MIT License](LICENSE).
