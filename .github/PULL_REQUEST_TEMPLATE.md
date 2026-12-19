## What does this change?

<!-- A short description of the change and why it is needed. -->

## How did you test it?

<!-- Commands you ran, platforms you tried, screenshots for interface changes. -->

## Checklist

- [ ] `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass
- [ ] Code on the audio thread does not allocate, lock or block
- [ ] Docs and `CHANGELOG.md` are updated
- [ ] Interface changes follow `docs/design-system.md` and work with the keyboard
