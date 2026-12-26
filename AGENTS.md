# Connectoid

Rust rewrite of Reflex for Pi on Linux, starting with Omarchy. Preserve the maintained Linux Reflex fork's behavior by default and check its source and tests before asking for a new decision. Pi Fabric stays an extension inside Pi; do not redesign Fabric here. Design and planning discussions do not authorize implementation without approval.

## Surfaces and traps

- Rust CLI/mover in `src/` (`Cargo.toml`, `edition = "2024"`); Pi extension in `pi/index.ts` and `pi/receipt.ts`; Rust and shell harnesses in `tests/`.
- `bun run build` invokes local `~/.forge/bin/rforge`; portable and CI builds use `cargo build --release --locked`.
- Test moves only on disposable projects; never run live handoff tests against real user repos. See [docs/handoff.md](docs/handoff.md).
- Keep [README.md](README.md) as a directory, not a status log.
- Use Pi Fabric `agents.spawn` (`readOnly: true` for one-off source checks) over Herdr Core for bounded Connectoid scouts; keep decisions and verification in main and never double-spawn the same scope.

## Scoped rules and docs

- Design, grilling, glossary, and Reflex notes: [.agents/rules/planning.md](.agents/rules/planning.md) and [docs/planning/README.md](docs/planning/README.md#resume-here).
- Build, session status, and move boundaries: [docs/handoff.md](docs/handoff.md).
- Terms and architecture: [GLOSSARY.md](GLOSSARY.md) and [docs/planning/reflex-notes.md](docs/planning/reflex-notes.md).
