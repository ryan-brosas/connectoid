# Check a Pi session and test a handoff

**Status works with Herdr Core. Test moves only on disposable projects.** The local test uses real Pi sessions and Fabric, a simulated Core and scripted model responses. It does not prove that a VPS can run B without the desktop.

## Check your session

From the Connectoid checkout, with Bun, Rust, Herdr Core, Pi and Fabric installed:

```sh
bun install --frozen-lockfile
bun run build
pi -e "$PWD/pi/index.ts"
```

Run `/connectoid status` in that Pi. To ask Fabric for the same information, call `fabric_exec` with this code:

```ts
return await extensions.connectoid_status({});
```

Compare `session.id`, `session.cwd`, `session.pane` and `machines`. Activity can change between calls. `current_pane` means Pi knows its own ID but Core has no session label. `unavailable` means there is no trustworthy live row. Neither allows a move. `machines: null` means discovery failed, while `[]` means no machines were listed. A connected machine is not necessarily ready.

`bun run build` invokes [Prism Forge](https://forge.prismsdk.dev/#s_rustc) at `~/.forge/bin/rforge`. It writes `target/release/connectoid`, which the extension invokes for each request. Rebuilding this binary requires no Pi or Fabric restart. To build without Forge, use `cargo build --release --locked`. `CONNECTOID_BIN` selects another executable. Loading the TypeScript extension into Pi is a separate step.

## Move boundary

Set `PI_FABRIC_ROOT` to the absolute path of the local Fabric package before starting Pi. `target/release/connectoid check vps` compares the installed Pi version and the bootstrap and runtime hashes on disk. `CONNECTOID_REQUIRE_AGY=1` also requires an `agy` executable. No probe installs software. A match does not verify the loaded build, sign-in, selected skills, model access or an ACP reply.

Only a saved, default-profile Pi running directly in a labelled Core terminal can move. `reflex.session` must be its ID or the exact transcript path. Shell-owned, kept and auto-removed source terminals are refused. Do not relabel a live terminal to bypass these checks.

`/connectoid move MACHINE /approved/parent` and the native `connectoid_move` tool both ask for confirmation. The mover copies Git-visible files, `.git` metadata and this conversation. **Use only a trusted, credential-free fixture.** Git config, history, untracked files and messages can contain secrets. There is no secret scrubber. A new private directory under the specified parent protects existing edits. Linked worktrees and symlinks are unsupported. The staged conversation uses an explicit mapped session path, not the destination's normal recent-session index. Cancelled or retried copies can leave private staging directories. Inspect them before cleanup.

`submitted` only means Core accepted the background command. Use `/connectoid progress` or `target/release/connectoid progress ID` on the source. `/connectoid cancel` works while queued or copying. The current copy step can finish before cancellation takes effect. The queue holds for up to an hour. A reload requests cancellation. A source close starts the non-cancellable phase.

`destination_ready` requires a live Pi reporting readiness and a fresh startup receipt matching the session, file, cwd, pane and enabled Fabric tool. This is weaker than a successful model turn. `recovered` means Pi reopened the original file locally. For `close_unconfirmed` or `recovery_needed`, inspect both machines with `hc ls --json` and `hc get ADDRESS --json` before taking action. Do not launch another writer or resend the last prompt. Queue records live in `~/.local/state/connectoid/` on the source.

## Behavior comparisons

The Linux reference is `../reflex` at `0c7840be52b292c2ff365eff6f610111cc900eab`. The Rust comparison is `../reflex/.pi/fabric/worktrees/sync-upstream` at `de76796aab58d5c3a79add35c54776550adb69dc`. No Reflex implementation was imported. See the [source map](planning/reflex-notes.md#linux-behavior-to-translate) for the daemon, rail and Rust paths. The Rust machine action is not the rail's per-pane move.

| Linux input → expected observation | Connectoid implementation | Executable evidence under `tests/` |
| --- | --- | --- |
| `daemon/src/hc.ts` and `main.ts`: A and B share a cwd. Select by Pi ID and pane, carry profile and activity. | `src/core.rs`, `pi/index.ts` | `status.rs`, `pi-status.mjs`, `parity.mjs` compare identity and six `agentOf` / `moveReadiness` snapshots. |
| `Service.qml` and `Rail.js`: busy, disconnected or held state waits. A fresh turn during copying forces another copy. Dismissal cannot interrupt close. | `src/handoff.rs`, `src/queue.rs`, `src/mover.rs` | `handoff.rs`, `queue.rs`, `parity.mjs`, `local-move.sh retry`, `cancel`, `cancel-copy`, `switch`. No cached daemon rows: missing snapshots are unavailable. |
| `scripts/reflex.sh sync`: conflicting edit or required file blocked by a directory. Reflex overwrites or returns zero with the file missing. Preserve both edits and reject an incomplete result instead. | `src/workspace.rs`, `src/transport.rs` | `two-homes.sh` reproduces both failures. `copy.rs` checks isolation and local history. `blocked` and `symlink` corrupt a successful extraction before verification. |
| `scripts/reflex.sh session`: transfer B only, remap the header and finish a partial record once. | `src/transcript.rs`, `src/mover.rs` | `two-homes.sh`, `transcript.rs`, `receiver.mjs`. The mover publishes a verified final snapshot rather than appending twice. |
| A listed host lacks a required program or has a different Fabric build. Keep the source open. | `src/environment.rs` | `readiness.rs`, `stale`. Pi-specific check, not a Reflex installer. |
| `linux/bin/reflex-move`: refuse wrong identity or failed close. After close, start Pi with `--session` and no prompt. Recover on confirmed failure, never duplicate an uncertain writer. | `src/main.rs`, `src/mover.rs`, `pi/receipt.ts` | `wrong`, `replaced`, `refuse-close`, `failed-resume`, `ambiguous`, `late`, `handoff.rs`. `parity.mjs` compares the launch with `resumeBody` and `route.ts:resumeArgs`. |
| Two conversations, one project, one uncommitted edit. A answers locally and only B reads the edit via Fabric. | `pi/index.ts`, `src/mover.rs` | `pair.mjs`, `receiver.mjs` check message histories and the actual tool result. `fixtures/hc` simulates the two machines and close. |

## Reproduce the checks

Run in the project root with Bash, Git, jq, GNU utilities, the pinned checkout and `../pi-fabric/dist/extension-bootstrap.js`. The offline commands need a populated Cargo cache. `tests/reference.sh` runs the Linux shell mover, the `move:` and `resume:` rail cases, and the daemon profiles, pause-preserve and laws suites. It unsets the three gate variables only for the daemon tests. Running those suites is not proof of complete Rust parity.

```sh
set -eu
bun run check
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
shellcheck -S warning tests/*.sh tests/fixtures/hc
CARGO_TARGET_DIR=target/cargo cargo test --locked --offline
CARGO_TARGET_DIR=target/cargo cargo build --release --locked --offline
CARGO_TARGET_DIR=target/prism ~/.forge/bin/rforge test --locked --offline --no-store --no-llvm-fallback
CARGO_TARGET_DIR=target/prism ~/.forge/bin/rforge build --release --locked --offline --no-store --no-llvm-fallback
for build in cargo prism; do
  export CONNECTOID_BIN="$PWD/target/$build/release/connectoid"
  bun tests/pi-status.mjs
  bun tests/parity.mjs
  bash tests/local-move.sh pair
  PI_FABRIC_ROOT="$PWD/../pi-fabric" "$CONNECTOID_BIN" check vps
done
bun run build --offline
export CONNECTOID_BIN="$PWD/target/release/connectoid"
bash tests/reference.sh
for mode in ok pair switch retry late failed-resume ambiguous cancel cancel-copy wrong replaced stale blocked symlink refuse-close; do
  timeout 40s bash tests/local-move.sh "$mode"
done
```

## Local verification record

`work/pi-handoff` started with the planning snapshot `77847fc`. Status landed at `7309a11`. The OC workspace and ZRO readiness lanes ran in separate worktrees. Their isolated verifiers lacked the offline package index. The same commands passed in the original worktrees with the host cache: `cargo test --locked --offline --test copy` (4) and `cargo test --locked --offline --test readiness` (8). The integrated commits are `e8619e4` and `4d462cc`. Rust integration followed at `09a0a6e`, the CLI driver at `9a7c07b`, Pi confirmation and process binding at `271e5ee`, and the Forge build script at `c986a5f`.

On this Linux host, Rust/Cargo 1.100.1 and Forge 0.2.3 passed the same 21 tests against the same `Cargo.lock`. Both release binaries passed the Pi status, parity and pair checks. Use Forge locally for this toolchain. This is compatibility evidence, not a speed comparison. The default release passed all 15 scenarios. The reference mover passed, as did 5 rail and 29 daemon tests. TypeScript, rustfmt, Clippy and ShellCheck passed. Contour flagged branching in the Pi move handler and lacks Rust coverage. The read-only reviewer returned no verdict.

**Still open:** the connected VPS had a different `dist/extension.js` despite a matching bootstrap. No update or live move ran. The live gate needs an approved workspace, compatible environment and confirmation. Verify A's local reply, then disconnect Omarchy and check B's own history and a real Fabric read remotely. Repeat busy and cancelled moves. Profile-aware moves, automatic setup, remembered mappings, exact daemon hold expiry, timing and byte metrics, and the remaining session controls are not verified here.

For the exact changed paths, run `git diff --name-only 77847fc..HEAD` on this branch.

### Changed paths

```text
.gitignore
Cargo.lock
Cargo.toml
README.md
bun.lock
docs/handoff.md
docs/planning/README.md
docs/planning/translation-plan.md
package.json
pi/index.ts
pi/receipt.ts
src/core.rs
src/environment.rs
src/handoff.rs
src/lib.rs
src/main.rs
src/mover.rs
src/queue.rs
src/transcript.rs
src/transport.rs
src/workspace.rs
tests/copy.rs
tests/fixtures/hc
tests/handoff.rs
tests/local-move.sh
tests/pair.mjs
tests/parity.mjs
tests/pi-status.mjs
tests/queue.rs
tests/readiness.rs
tests/receiver.mjs
tests/reference.sh
tests/status.rs
tests/transcript.rs
tests/transport.rs
tests/two-homes.sh
tsconfig.json
```
