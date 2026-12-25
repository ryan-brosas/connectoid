# Connectoid

Connectoid is a Rust rewrite of Reflex for Pi on Linux, starting with Omarchy. It manages Pi sessions across machines and moves a selected session without disturbing the others. Pi Fabric stays an extension inside Pi.

## Prerequisites

- Rust toolchain supporting `edition = "2024"` (`Cargo.toml`)
- Bun (`bun.lock` and `pi/index.ts`)
- Herdr Core, Pi, and Pi Fabric for live session status and handoff checks

## Quickstart

Install extension dependencies, build the release binary, and load the Pi extension:

```sh
bun install --frozen-lockfile
cargo build --release --locked
pi -e "$PWD/pi/index.ts"
```

On hosts with Prism Forge installed, `bun run build` runs `~/.forge/bin/rforge build --locked --release --no-llvm-fallback`. Both build commands write `target/release/connectoid`. Inside Pi, run `/connectoid status` or call `extensions.connectoid_status({})` through `fabric_exec`. See [docs/handoff.md](docs/handoff.md) for move boundaries and live checks.

## Verification

These checks run locally and in [`.github/workflows/ci.yml`](.github/workflows/ci.yml):

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
bun install --frozen-lockfile && bun run check
bash -n tests/*.sh tests/fixtures/hc && shellcheck -S warning tests/*.sh tests/fixtures/hc
```

End-to-end shell harnesses in `tests/` (`local-move.sh`, `reference.sh`, `status-pair.sh`, `two-homes.sh`) require local Pi Fabric, Reflex, or live Herdr Core fixtures and do not run in GitHub Actions.

## Where to look

| I want to… | Read |
| --- | --- |
| Build Connectoid and check a Pi session | [Handoff guide](docs/handoff.md) |
| Check current design scope and open questions | [Planning brief](docs/planning/README.md) |
| Understand a term | [Glossary](GLOSSARY.md) |
| See why a decision was made or challenged | [Grilling log](docs/planning/grilling.md) |
| Check what Reflex already does | [Reflex and storage notes](docs/planning/reflex-notes.md) |
| Plan the first Omarchy-to-VPS handoff | [Rust translation plan](docs/planning/translation-plan.md) |
| Continue the interview in Pi | [Project instructions](AGENTS.md) |
