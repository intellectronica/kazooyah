# Agent and Contributor Guidelines

This repository hosts **Kazooyah**, an expressive virtual kazoo instrument built in Rust.

## Repository Workflow

- Always work directly on `main`. Do not create feature branches or git worktrees.
- Sync and share changes frequently with `git pull --rebase && git push`.
- Only stage paths you own (for example `git add crates/kazooyah-dsp/`); never run `git add -A` or `git add .` when working alongside other contributors or agents.
- Use `trash` rather than `rm` when deleting files or directories so deletions remain recoverable.
- Use British English in all documentation, UI copy, and code comments (for example: *colour*, *initialise*, *normalise*, *modelled*, *real-time*).

## Quality & Testing

- Run `cargo test` (and `cargo clippy` when applicable) before pushing.
- If a crate is not yet listed in the root workspace `members`, run checks with `--manifest-path crates/<crate>/Cargo.toml`.
- Keep changes minimal, focused, and strictly within the files you own.

## Audio Real-Time Safety

All audio-thread DSP code must be strictly real-time safe:

- No heap allocations (`Vec::push`, `String`, `Box`, etc.).
- No locks, mutexes, blocking channels, or thread sleeps.
- No file, network, or console I/O.
- Communicate between the audio thread, UI thread, and plugin host exclusively through lock-free atomics or fixed-capacity SPSC queues.
- Guard against `NaN`, `Inf`, and denormals across extreme parameter values.
