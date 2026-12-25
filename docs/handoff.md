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

Set `PI_FABRIC_ROOT` to the absolute path of the local Omarchy Fabric package before starting Pi. `target/release/connectoid check vps` is read-only. `disk_match` means the selected files match, not that Pi loaded them. `update_needed` applies only to Fabric. `pi_mismatch`, a missing prerequisite or a disconnected machine blocks the move. `CONNECTOID_REQUIRE_AGY=1` requires an `agy` executable during read-only `check`. Selecting an `antigravity` model in Pi enables this requirement on both `/connectoid move` and `connectoid_move`, and cancels a queued move if Antigravity selection changes. During a confirmed move, Connectoid verifies destination `agy login --status`, ACP protocol v1 initialization (`agy acp --stdio`) and the requested `pi-antigravity-bridge` model in the destination probe before closing the source, launches the destination with `AGY_ENGINE=acp`, and rejects a resumed receipt with the wrong model without reopening a second writer. None of these checks sends a model prompt or proves a live ACP reply.

One **Move** confirmation covers the displayed build on the selected Core machine. The mover rechecks the machine ID and build after queueing. It never installs Pi, dependencies or a different release. There is no standalone installer. The destination needs an existing Fabric installation, its dependencies, GNU tools and a writable package parent if an update is necessary.

Rust hashes relative names and contents in `package.json`, `dist/` and `skillsets/`, excluding maps and declarations. For a mismatch it stages those files beside the installed package, reuses destination dependencies and checks the staged hash. A fresh, offline Pi starts in the private handoff directory, not the Git tree, so its own `.pi` files do not change the manifest. It must read a random marker in the mapped workspace through Fabric. Only a verified candidate can become `.connectoid-fabric-<digest>`. Pi selects it with `-e`. The normal installation and settings stay in place. A failed setup stops before closing B. There is no automatic fallback. Private staging directories can remain after failure.

Only a saved, default-profile Pi running directly in a labelled Core terminal can move. `reflex.session` must be its ID or the exact transcript path. Shell-owned, kept and auto-removed source terminals are refused. Do not relabel a live terminal to bypass these checks.

`/connectoid move MACHINE /approved/parent` and the native `connectoid_move` tool both ask for confirmation. The mover copies Git-visible files, `.git` metadata and this conversation. **Use only a trusted, credential-free fixture.** Git config, history, untracked files and messages can contain secrets. There is no secret scrubber. A new private directory under the specified parent protects existing edits. Linked worktrees and symlinks are unsupported. The staged conversation uses an explicit mapped session path, not the destination's normal recent-session index. Cancelled or retried copies can leave private staging directories. Inspect them before cleanup.

`submitted` only means Core accepted the background command. Use `/connectoid progress` or `target/release/connectoid progress ID` on the source. `/connectoid cancel` works while queued or copying. The current copy step can finish before cancellation takes effect. The queue holds for up to an hour. A reload requests cancellation. A source close starts the non-cancellable phase.

`destination_ready` requires a live Core Pi and a new receipt for B’s session ID, file, mapped cwd and pane. Both the probe and the resumed Pi must show that `fabric_exec` belongs to the selected extension, that `prewalk.status` reports the expected entry and lazy runtime paths with matching loaded and disk hashes, and that Fabric returned a fresh file marker. The tree digest covers imported chunks on disk. Fabric reports loaded hashes for the entry and lazy module, not each chunk. A file read alone does not prove model access, project-specific extensions or a successful turn after disconnect.

`recovered` means Pi reopened the original file locally. For `close_unconfirmed` or `recovery_needed`, inspect both machines with `hc ls --json` and `hc get ADDRESS --json` before taking action. Do not launch another writer or resend the last prompt. Queue records live in `~/.local/state/connectoid/` on the source.

## Behavior comparisons

The Linux reference is `../reflex` at `0c7840be52b292c2ff365eff6f610111cc900eab`. The Rust comparison is `../reflex/.pi/fabric/worktrees/sync-upstream` at `de76796aab58d5c3a79add35c54776550adb69dc`. No Reflex implementation was imported. See the [source map](planning/reflex-notes.md#linux-behavior-to-translate) for the daemon, rail and Rust paths. The Rust machine action is not the rail's per-pane move.

| Linux input → expected observation | Connectoid implementation | Executable evidence under `tests/` |
| --- | --- | --- |
| `daemon/src/hc.ts` and `main.ts`: A and B share a cwd. Select by Pi ID and pane, carry profile and activity. | `src/core.rs`, `pi/index.ts` | `status.rs`, `pi-status.mjs`, `parity.mjs` compare identity and six `agentOf` / `moveReadiness` snapshots. |
| `Service.qml` and `Rail.js`: busy, disconnected or held state waits. A fresh turn during copying forces another copy. Dismissal cannot interrupt close. | `src/handoff.rs`, `src/queue.rs`, `src/mover.rs` | `handoff.rs`, `queue.rs`, `parity.mjs`, `local-move.sh retry`, `cancel`, `cancel-copy`, `switch`. No cached daemon rows: missing snapshots are unavailable. |
| `scripts/reflex.sh sync`: conflicting edit or required file blocked by a directory. Reflex overwrites or returns zero with the file missing. Preserve both edits and reject an incomplete result instead. | `src/workspace.rs`, `src/transport.rs` | `two-homes.sh` reproduces both failures. `copy.rs` checks isolation and local history. `blocked` and `symlink` corrupt a successful extraction before verification. |
| `scripts/reflex.sh session`: transfer B only, remap the header and finish a partial record once. | `src/transcript.rs`, `src/mover.rs` | `two-homes.sh`, `transcript.rs`, `receiver.mjs`. The mover publishes a verified final snapshot rather than appending twice. |
| A matching bootstrap can hide a changed chunk. Verify only the confirmed build and machine. A failing probe must keep B and the previous package usable. | `src/environment.rs`, `src/fabric.rs`, `src/transport.rs`, `pi/receipt.ts` | `readiness.rs`, `ok`, `pair`, `stale`, `interrupted`, `missing`, `failed-load`, `rebound`, `changed-build`, `pi-mismatch`, `disconnected`, `cancel-update`. This is a Pi-specific gate. |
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
cargo test --locked --offline
CARGO_TARGET_DIR=target/cargo cargo build --release --locked --offline
~/.forge/bin/rforge test --locked --offline --no-store --no-llvm-fallback
CARGO_TARGET_DIR=target/prism ~/.forge/bin/rforge build --release --locked --offline --no-store --no-llvm-fallback
for build in cargo prism; do
  export CONNECTOID_BIN="$PWD/target/$build/release/connectoid"
  bun tests/pi-status.mjs
  bun tests/parity.mjs
  bash tests/local-move.sh pair
  PI_FABRIC_ROOT="$PWD/../pi-fabric" "$CONNECTOID_BIN" check vps
done
bun run build --offline
env -u CONNECTOID_BIN bun tests/pi-status.mjs
# With a connected machine named vps, uuidgen and local Herdr Core:
bash tests/status-pair.sh
export CONNECTOID_BIN="$PWD/target/release/connectoid"
bun tests/parity.mjs
PI_FABRIC_ROOT="$PWD/../pi-fabric" "$CONNECTOID_BIN" check vps
bash tests/reference.sh
for mode in ok pair switch retry late failed-resume ambiguous cancel cancel-copy wrong \
  replaced stale blocked symlink refuse-close full interrupted missing failed-load \
  pi-mismatch rebound changed-build disconnected cancel-update cancel-changed wrong-cwd \
  agy-missing agy-signed-out agy-broken agy-no-bridge agy-other-model agy-ok agy-any \
  agy-fallback agy-switch; do
  timeout 70s bash tests/local-move.sh "$mode"
done
for pass in 0 1 2 3 4 5; do
  for mode in ok pair; do CONNECTOID_TRACE=timing bash tests/local-move.sh "$mode"; done
done
```

## Local move outcomes

After a mover claims a job, it records the outcome in a private `~/.local/state/connectoid/outcome.<random>.json` file on the source. Progress files remain separate. Status, preflight and declining Move create no outcome. There is no upload. A write failure warns without triggering a second handoff.

The record contains only categories, counts, durations, booleans and nulls. `last_completed` names the last confirmed handoff stage. `outcome` is the final queue result. `resume` describes the destination attempt, even if Pi later reopens locally. `workspace_match` is null without evidence and false for a wrong destination folder. `model_override` stays null because Move has no model decision to override. Records do not include session IDs, machine names, prompts, paths, commands or errors.

`queue_ms` includes pre-close waiting and readiness polling outside staging. `staging_ms` includes preflight, copies and the runtime probe across attempts. `close_to_ready_ms` runs from confirmed source closure to verified destination readiness, or stays null. `retries` counts additional staging attempts, not idle polls. Each transfer records the payload category, bytes acknowledged by Core, upload and verification time, and verification result. Bytes exclude transport framing. The final transcript is a complete refreshed copy, not a delta.

```sh
export CONNECTOID_BIN="$PWD/target/release/connectoid"
for mode in pair wrong-cwd cancel-changed; do
  CONNECTOID_TRACE=metrics bash tests/local-move.sh "$mode"
done
for pass in 0 1 2 3 4 5; do
  CONNECTOID_TRACE=metrics bash tests/local-move.sh retry
done
```

## Local verification record

`work/pi-handoff` started with the planning snapshot `77847fc`. Status landed at `7309a11`. The OC workspace and ZRO readiness lanes ran in separate worktrees. Their isolated verifiers lacked the offline package index. The same commands passed in the original worktrees with the host cache: `cargo test --locked --offline --test copy` (4) and `cargo test --locked --offline --test readiness` (8). The integrated commits are `e8619e4` and `4d462cc`. Rust integration followed at `09a0a6e`, the CLI driver at `9a7c07b`, Pi confirmation and process binding at `271e5ee`, and the Forge build script at `c986a5f`.

At `d2ef06f`, Rust/Cargo 1.100.1 and Forge 0.2.3 passed the same 21 tests against the same `Cargo.lock`. Both release binaries passed the Pi status, parity and pair checks. Use Forge locally for this toolchain. This is compatibility evidence, not a speed comparison. The default release passed all 15 scenarios. The reference mover passed, as did 5 rail and 29 daemon tests. TypeScript, rustfmt, Clippy and ShellCheck passed. Contour flagged branching in the Pi move handler and lacks Rust coverage. The read-only reviewer returned no verdict.

### Selected-destination checks

At `d2ef06f`, Pi stopped before confirmation for a stale host. It treated a Pi version mismatch as an update too. `5c43535` separated Pi mismatch from Fabric drift. `ffa7690` added selected-build approval, staged verification and a second read on resume. The simulated Core now passes the actual `--session` and `-e` arguments through to Pi. Without `-e`, the configured copy also registered `fabric_exec` and the receiver rejected the conflict.

**Machine binding at `9526c54`.** The independent reviewer of `ffa7690` noted that a machine alias could change between checking the ID and running `hc exec`. Core accepted the same read-only probe by ID. The final code uses that ID for `exec` and `run` as well as checking the alias. Simulated Core rejects a name in either position. No live `hc run --on` was attempted.

Cargo 1.100.1 and Forge 0.2.3 each passed 24 Rust tests against the unchanged lockfile. The default release matched the separate Forge build byte for byte (SHA-256 `d9849fb81618776c469dfb14b3264b62c35a8836aae27c9fea8b9038a248d2ba`). All 24 scenarios passed on that executable. Both toolchains passed Pi status, six snapshot comparisons, queue and resume checks, the A/B test and the read-only `vps` check. The Linux mover, 5 rail tests, 29 daemon tests, two-home reproduction, TypeScript, rustfmt, Clippy and ShellCheck passed. Contour flagged branching in `pi/index.ts` and did not analyze Rust. The final ID change was reviewed and tested locally, not independently signed off.

**Reload experiment.** With Pi 1.11.0 and a disposable copy of the Omarchy build, changing `dist/fabric-runtime-state.js` changed the disk digest from `6b7574d8` to `44e701fa`. `session.reload()` still reported `6b7574d8` loaded and `stale: true` even though a file read worked. A fresh process reported `44e701fa` for both and read the marker. No daemon restart was needed for this operation. This does not test daemon upgrades.

**Timing at `ffa7690`.** Five warm runs after one discarded pair, default Forge release, local disposable homes and simulated Core. Median read-only check: 58 ms current (51–64), 57 ms stale (51–64). Median setup, from the last receipt-file check through the first post-probe workspace recheck: 1,900 ms current (1,837–2,358), 2,221 ms with update (2,197–2,471). Each current run installed zero copies. Each stale run installed one on the selected host. This measures setup, not network transfer or model latency. On the actual connected VPS, five warm alternating read-only checks took 2,272 ms median at `d2ef06f` and 2,745 ms at `ffa7690`. Both reported drift. The baseline had no successful update path.

### Live VPS handoff

On 2026-12-25, the owner approved `/home/utopia/connectoid-dogfood` on `vps`. Core's SSH target resolved to the VPS's Tailscale address. Pi 1.11.0 answered a test prompt with its own login before the move. We did not copy provider credentials or change network settings. The fixture ignored `/.pi/fabric/` to keep local mesh and cache files out of the transfer.

**Refusal at `29a1acb`.** The first confirmed move installed the selected Fabric build alongside the configured package. The probe read the file, but the next checksum check rejected `.git/index`. B stayed open. On a private copy, `GIT_TRACE2_EVENT` showed that a startup `git status` with `core.untrackedCache=true` rewrote the untracked cache for the new path. The staged blob had not changed. The same probe with `GIT_OPTIONAL_LOCKS=0` read the marker without changing any index bytes.

**Fix at `64576c1`.** `src/fabric.rs` sets that variable only for the readiness probe. The manifest still covers the entire index. `tests/local-move.sh ok` and `pair` replay the Git scan and compare the two indexes. The old release failed `ok` on the index difference. Both patched releases passed both cases. The [local checks](#reproduce-the-checks) passed 25 Rust tests per toolchain, all 26 release scenarios, 5 rail tests and 29 daemon tests. The default Forge release matched a rebuild without the store. Its SHA-256 was `7f8317ab5a264dc53d88fa13ed898e2d3f73b57efc9b5a150b01a6f9b3d69179`.

**Connected results.** Two labelled Pi sessions shared a Git checkout. Each had a separate test string. We used `/connectoid move vps /home/utopia/connectoid-dogfood` in the selected Pi, checked `progress` and compared the [outcomes](#local-move-outcomes) with Core and both transcripts.

- **Idle B, Forge.** Core reported B finished locally and removed it from the live list. A answered locally. B resumed on the VPS with the original ID and mapped directory. After the header, the source records matched the destination prefix byte for byte. No A transcript arrived. The committed blob, staged blob, unstaged edit and untracked file all matched. Each recalled its own marker. B's new `fabric_exec` result and answer both contained the exact edit, which was absent from the prompt and earlier turns.
- **Cancelled, Cargo.** A second disposable B was waiting for a local tool result. We confirmed Move, verified `queued` and used `/connectoid cancel`. The outcome recorded zero uploads. No new directory, remote session or pane appeared. B completed its original turn locally.
- **Busy B, Cargo.** We repeated the request during another tool call and let the turn finish. One B resumed automatically. The final answer appeared once in its history. B recalled that answer and its own marker and read the edit through Fabric. A answered locally. Neither received the other's follow-up.

Both moves reused the verified Fabric build without uploading it again. We exited the test sessions and retained the private copies. Omarchy stayed online for these runs.

### Handoff with the desktop link blocked

On 2026-12-25 at `42beb00`, we repeated the handoff on `utopia-1`, the Tailscale name for `vps`. The Forge release matched `64576c1`. A answered locally after the moves. Each remote Pi had the original session ID, the mapped working directory and zero new turns. The source records after each JSONL header matched the destination prefix byte for byte.

A job on the VPS checked that it could reach Omarchy over IPv4 and IPv6. We blocked traffic in both directions between the two Tailscale peers for 34 seconds. The temporary rules expired automatically. The job waited for both ping and TCP port 22 to fail on both addresses before sending distinct follow-ups through the VPS's own `hc`. It checked the link during the turns and again after both replies, then verified that connectivity returned.

- Idle and busy B each received one prompt. Each ran `fabric_exec` once. The last assistant message in each transcript contained its own original UUID and the exact uncommitted edit. Neither value was in the follow-up. Neither session received another session's prompt. A received neither remote follow-up.
- The busy move waited for the tool call to finish. Its final reply appeared once in the transferred history. A separate cancellation while queued recorded zero uploads, launched no receiver and let the local turn finish.
- Core reported a lost connection on the first read after the interruption. We read the existing results after reconnection without sending either prompt again. The private `verify.gKrqlpWb/` directory under the approved parent contains the observer, event log and two result files. All test terminals exited.

This verifies the [handoff after disconnect](planning/translation-plan.md#pr-4-move-b-and-recover-if-it-fails). The desktop stayed powered on. The [fresh login and restart check](planning/grilling.md#q12-what-if-pi-needs-a-login-on-the-vps) remains separate.

### Dogfood measurements

`810b9d8` added the paired status check. `3bd8743` added the outcome record, corrected a cancellation race and passed 25 Rust tests under both Cargo and Forge. The default Forge release (`c5cab2e343cad465ba263d15fbb607f6849e799e600603d446b3f9ee45473a68`) passed all 26 local scenarios. Both releases passed status, parity, the simulated A/B handoff and the read-only VPS check. The reference mover, 5 rail tests, 29 daemon tests and static checks passed.

**Local Core.** Two labelled Pi SDK sessions shared a cwd in separate Herdr terminals. Each ran one warm-up, five timed commands and one scripted “Is my VPS ready?” turn. The model received the native tool result through Fabric. Every request used one `hc ls` and one `hc get`. The wrapper rejected other Core operations. The ten connected refreshes took 15–21 ms from command to notification. A second pair with `machines` filtered to `[]` took 19–21 ms. This includes the wrapper and concurrent test load. It does not prove routing by a real model or a machine with no configured VPS.

**Simulated transfer.** The `retry` fixture now disconnects after the move queues. It makes B busy on reconnect, changes the edit after the first copy, and checks that B reads the completed edit. The receiver verified the bytes independently. These are medians and ranges over five warm runs on local disposable homes. They include process startup, concurrent tests and transport simulation. They are not estimates of VPS latency or a speedup.

| Interval | Median ms | Range ms | Payload bytes per run |
| --- | ---: | ---: | ---: |
| Queue and readiness polling | 1,553 | 1,548–1,574 | |
| Staging across both attempts | 4,438 | 3,874–5,451 | |
| First project upload | 39 | 24–45 | 51,200 |
| Repeat project upload | 36 | 29–44 | 51,200 |
| First initial transcript | 40 | 26–54 | 253 |
| Repeat initial transcript | 35 | 29–47 | 253 |
| Final refreshed transcript | 35 | 32–49 | 373 |
| Confirmed close to readiness | 2,183 | 1,960–2,957 | |

The upload rows are parts of the longer intervals. Do not add them together. In `pair`, both scripted consumers received their own prompt. The fixture counted zero crossed prompts and zero duplicate launches. In `wrong-cwd`, the copy succeeded but Pi reported the wrong folder. Recovery did not overwrite the mismatch or expose the injected error. In `cancel-changed`, the old CLI reported `refused` after the queue had accepted cancellation. The CLI, queue and outcome now agree on `cancelled`.

### Antigravity readiness checks

On 2026-12-25 at `a3ebc65`, the Forge release (`f6ce057604dfb74f0b7491f58e5a0311d3e81c4b59b46933e7107410650a7ce4`, identical to `target/prism/release/connectoid`) passed all 35 `tests/local-move.sh` scenarios, including nine `agy-*` cases: missing CLI on both Pi entry points (`agy-missing`), signed-out CLI (`agy-signed-out`), wrong JSON-RPC initialize ID (`agy-broken`), missing bridge (`agy-no-bridge`), wrong bridge model (`agy-other-model`), selected-model restore through Pi's session services (`agy-ok`), wildcard Antigravity requirement (`agy-any`), post-close wrong-model fallback returning `recovery_needed` with one launch (`agy-fallback`), and queued cancellation on model change (`agy-switch`).

Both Cargo (`d0970eb93b0c392b0703ca160a5041fe9ff7204938eac0461c7b6a8a43fca61c`) and Forge passed 25 Rust tests, `tests/pi-status.mjs`, `tests/parity.mjs`, `tests/local-move.sh pair`, and both read-only `vps` checks (`disk_match` by default; `missing_agy` with `CONNECTOID_REQUIRE_AGY=1`). `tests/reference.sh`, `tests/status-pair.sh`, `bun run check`, `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings`, and `shellcheck -S warning tests/*.sh tests/fixtures/hc` also passed.

Live checks on Omarchy (`agy 1.6.4`, `../pi-extensions` `9de2a10e`, `../pi-fabric` `b6b18c0a`):

- A disposable Pi running `antigravity/gemini-4-hydrogen` ran `/connectoid move vps /home/utopia/connectoid-dogfood` with no manual `CONNECTOID_REQUIRE_AGY` flag and stopped at `missing_agy` before confirmation, with zero model turns and `null` progress.
- Running the mover's shell protocol against the local `agy` binary matched `Signed in as` and returned ACP protocol version 1 from `Antigravity ACP Server`.
- Running the production probe locally with `CONNECTOID_PROBE_AGY=gemini-4-hydrogen` reported `read: true`, `agyModel: "gemini-4-hydrogen"`, and non-stale Fabric runtime.

`vps` (`utopia-1`) still lacks `agy` and `pi-antigravity-bridge`, so no live Antigravity handoff or ACP reply has run on the VPS yet.

### Changed paths since `d2ef06f`

Run `git diff --name-only d2ef06f..HEAD` on `work/pi-handoff`.

```text
docs/handoff.md
docs/planning/README.md
docs/planning/translation-plan.md
pi/index.ts
pi/receipt.ts
src/antigravity.rs
src/environment.rs
src/fabric.rs
src/handoff.rs
src/lib.rs
src/main.rs
src/metrics.rs
src/mover.rs
src/queue.rs
src/transport.rs
tests/fixtures/hc
tests/handoff.rs
tests/local-move.sh
tests/pair.mjs
tests/parity.mjs
tests/pi-status.mjs
tests/readiness.rs
tests/receiver.mjs
tests/status-pair.sh
tests/status.rs
```
