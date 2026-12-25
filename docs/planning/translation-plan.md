# Translate the Linux Reflex handoff to Rust

[Planning brief](README.md) · [Linux source map](reflex-notes.md#linux-behavior-to-translate) · [Reference checks](reflex-notes.md#reference-checks-to-rerun)

**First dogfood run.** Start Pi sessions A and B in one Omarchy project. Move B to an existing VPS. A must still answer locally. B must answer there with its own history and read the uncommitted edit through `fabric_exec` after Omarchy disconnects.

The owner approved starting the translation in this order. See the [implementation and test record](../handoff.md) for what works. Use Linux Reflex `0c7840be` as the behavior reference. Compare the Rust tree at `de76796a` without importing source until [Q5b](grilling.md#q5b-can-connectoid-reuse-reflex-source) is settled. Keep Herdr Core for terminals and transport. Pi owns the conversation. Fabric stays inside Pi.

## Landing order

Start PR 1 on a work branch. Branch PRs 2 and 3 independently after PR 1. PR 4 needs both. Run the first handoff before extending the controls in PR 5. The paths below describe proposed edits, not existing files.

| PR | Depends on | Proposed files | Result |
| --- | --- | --- | --- |
| 1 | None | `Cargo.toml`, `Cargo.lock`, `src/{main,core,status}.rs`, `pi/index.ts`, `tests/status.rs` | Identify the current Pi session and its possible destinations. |
| 2 | 1 | `src/{workspace,transcript}.rs`, `tests/copy.rs` | Stage and verify one project and one conversation without closing Pi. |
| 3 | 1 | `src/{machines,environment}.rs`, `tests/readiness.rs` | Establish whether the chosen host can run the requested Pi environment. |
| 4 | 2 and 3 | `src/{main,handoff,metrics}.rs`, `pi/index.ts`, `tests/handoff.rs` | Move once, wait when busy, and recover on failure. |
| 5 | 4 | `src/{dispatch,stopped}.rs`, `pi/index.ts`, `tests/dispatch.rs` | Send, start and resume from Pi without misrouting a request. |

For each PR, include the module declarations and test fixtures it needs. Keep the Pi extension thin. Rust owns the move after the source Pi process exits. The [rail's per-pane command](reflex-notes.md#actions-and-the-linux-rail) is the reference. Do not call the machine-wide `move` action for B.

**Verification.** Run the tests, drive the live check, and measure the listed cost before landing each PR. Replay equivalent inputs against the parent revision first, or Linux Reflex when the operation is new. Use the same hosts and files. Compare five warm runs and investigate a median above 1.25 times the baseline before proceeding. This is a proposed review trigger, not a release target. Keep checks that preserve work even if they cost time. Ask the owner to review changes to commands, prompts, status and recovery before merging.

**Build choice.** Keep a normal Cargo workspace. On Omarchy, try [Prism Forge](reflex-notes.md#prism-forge-build-check) alongside Cargo on the same locked crate. Compare test results and run the same live check with both binaries. If the compiler version is unsupported or results differ, use Cargo. A VPS running a built binary should not need either compiler.

## Reading the checklist

The 22 original criteria remain intact. The record went from 0 checked at `d2ef06f` to 3 after reconciliation, 6 at `a32c835`, 10 at `3bd8743` and 11 at `64576c1`. After the [disconnected handoff at `42beb00`](../handoff.md#handoff-with-the-desktop-link-blocked), **12 are complete and 10 remain open**. The [local checks](../handoff.md#reproduce-the-checks) use scripted replies. The VPS runs used real models.

## PR 1. Identify B without changing it

- [x] Read the current session ID and folder through the [Pi extension](reflex-notes.md#pi-extension-entry-points). Match them to the Core pane and machine. Accept the Pi ID or corresponding transcript path. A folder alone cannot distinguish A from B. Expose one read-only status operation to `/connectoid status` and a native Pi tool callable through `fabric_exec`.
  **Verified, `7309a11`.** `src/core.rs` binds ID or transcript label to the local Core address, foreground folder and machine list. `tests/status.rs` checks A/B identity. `tests/pi-status.mjs` drives both `pi/index.ts` surfaces against live Core in a disposable SDK session.
- [ ] Test two sessions in one folder, missing identity, a non-Pi pane, and a disconnect followed by an empty snapshot. Keep held rows distinguishable from live ones. Never infer a move target from the newest file.
  **Partial, `3bd8743`.** `tests/status.rs` feeds `src/core.rs` a live row, disconnect, empty listing and stale `get`. The pane stays unavailable until a fresh live listing. `tests/local-move.sh retry` now disconnects after queueing. No retained-row lifecycle or timed reconnect comparison yet.
- [ ] In B, ask “Is my VPS ready?” and run the command. Both must identify B, agree on the host state and leave A and B untouched. Repeat with no VPS configured. Confirm the native tool actually ran.
  **Partial, `810b9d8`.** `tests/status-pair.sh` starts two labelled local Core terminals in one project. In each, `tests/pi-status.mjs` asks the exact question, checks the waiting model receives `fabric_exec` output and compares the command. The empty listing is filtered, not an unconfigured Core, and the model’s choice is scripted.
- [x] Measure time to show current state and count Core requests per refresh. A status check must start zero moves or installs.
  **Measured, `810b9d8`, rerun at `3bd8743`.** `tests/status-pair.sh` records a warm-up and five timed `/connectoid status` calls in each Pi. `src/core.rs` makes one list and one get per request. No other Core calls, moves or installs. [Times and limitations](../handoff.md#dogfood-measurements).

## PR 2. Verify the files before closing anything

- [ ] Use the approved project mapping for this machine. Map the repository root, Pi's working subdirectory, the session folder and the JSONL header together. Copy Git-visible changes, local history and only B's transcript. Preserve the profile. Repeat the copy without duplicating records.
  **Partial.** `src/workspace.rs` and `src/transcript.rs` cover Git files, history, nested cwd and B-only refresh (`tests/copy.rs`, `tests/transcript.rs`). No remembered mapping or profiled move.
- [x] Reproduce the [two-home cases](reflex-notes.md#two-disposable-homes). Check file types and contents, not the copy exit code. Preserve a conflicting VPS checkout in place and use a separate workspace. Insufficient space or an incomplete copy must leave the source open. Never apply a merge without approval.
  **Verified in automation and simulation, `e8619e4`, `09a0a6e`, `ffa7690`.** `tests/two-homes.sh` reproduces both Reflex failures. `tests/copy.rs` checks `src/workspace.rs` isolation and types. `tests/local-move.sh ok` preserves the old VPS edit. `blocked`, `symlink` and `full` exercise `src/transport.rs` and refuse close on wrong types or simulated disk exhaustion.
- [ ] On a disposable VPS project, stage a mounted project twice. Inspect the index, untracked file and both conflicting edits. Open the staged transcript with Pi's session reader. Verify B's ID and mapped directory, no A transcript, no duplicate final line and no second folder prompt. Neither live session should move yet.
  **Partial, `64576c1`.** The live move preserved the committed, staged, unstaged and untracked content and resumed only B in the mapped directory. This did not test two stage-only copies of a mounted project with conflicting edits and no second prompt.
- [x] Measure first and repeat transfer time and bytes. Count transcript bytes separately from project bytes.
  **Measured in simulation, `3bd8743`.** `src/transport.rs` measures uploads. `tests/local-move.sh retry` checks two project archives, both initial transcripts and the final transcript against receiver byte counts. The consumer sees the edit from the second copy. [Results](../handoff.md#dogfood-measurements).

## PR 3. Check the selected VPS

- [ ] Distinguish a saved host, a connected host and a usable Pi environment. Check the working folder, Pi, selected skills and exclusions, model access, and the Fabric build Pi actually loaded. Check `agy acp` when using Antigravity. Keep sign-in separate from project transfer.
  **Partial, `5c43535`, `ffa7690`, `64576c1`, `a3ebc65`.** `src/environment.rs` distinguishes disconnected, incompatible and matching hosts. `src/fabric.rs` and `pi/receipt.ts` verified the loaded build and mapped read on `vps`. `src/antigravity.rs`, `pi/index.ts` and `pi/receipt.ts` bind Antigravity readiness to Pi’s selected model, verify `agy login --status`, ACP protocol v1 initialization (`agy acp --stdio`) and the requested `pi-antigravity-bridge` model before closing B, and launch required destination resumes with `AGY_ENGINE=acp` ([evidence](../handoff.md#antigravity-readiness-checks)). A separate non-AGY model turn worked on `vps`, and `agy` sign-in, ACP init and bridge probing passed locally on Omarchy, while `vps` still reports `missing_agy`. The probe still does not test non-AGY model access, selected skills or exclusions.
- [x] Test two builds with the same version, an unloaded update, a missing dependency and two older hosts. Outside a handoff, require approval. A confirmed [Move](grilling.md#q16a-does-move-authorize-a-fabric-update) covers the latest local Omarchy build only on the selected host. Keep the source available if setup fails. Do not silently decide [Q17](grilling.md#q17-what-if-the-latest-build-fails-on-the-destination).
  **Verified in automation and simulation, `5c43535`, `ffa7690`, `9526c54`.** `pi/index.ts` confirms the host and build once. `src/fabric.rs` stages only that build and `pi/receipt.ts` requires a fresh read. `tests/local-move.sh pair` checks a changed imported chunk, a decline, one installation, an unchanged second host and B’s consumer response. `stale`, `missing`, `interrupted`, `failed-load`, `cancel-update`, `changed-build`, `rebound`, `disconnected` and `pi-mismatch` cover refusal and cancellation. No standalone update path or automatic fallback.
- [ ] With the desktop offline after setup, start Pi directly on the VPS. Get a model response, use an included skill and read a local file through `fabric_exec`. Select Antigravity through `/model` and confirm an ACP reply in that session. No second host should change.
  **Open, live.** The [link test](../handoff.md#handoff-with-the-desktop-link-blocked) verified resumed conversations. It did not start a fresh Pi with the desktop powered off, exercise an included skill or verify ACP. `agy` was missing.
- [x] Measure time to check a current host separately from time to update a stale one. A current host needs zero reinstalls.
  **Measured in simulation, `ffa7690`.** `CONNECTOID_TRACE=timing` in `tests/local-move.sh ok` and `pair` measures `src/fabric.rs` setup separately from inspection. Five warm runs: 58 ms median current check, 1,900 ms current setup with zero installs, 2,221 ms stale setup with one install. [Method and live read-only comparison](../handoff.md#selected-destination-checks). No VPS update timing.

## PR 4. Move B and recover if it fails

- [x] Route the command and conversational request through the same confirmed operation. Bind the request to B, its source pane and the selected machine. Record [local outcomes](grilling.md#q11-what-should-we-record-during-dogfooding) without names, paths, messages, credentials or raw errors.
  **Verified in simulation, `810b9d8`, `3bd8743`.** `tests/pair.mjs` drives the shared `pi/index.ts` command and conversational request. `src/mover.rs`, `src/metrics.rs` and `src/queue.rs` record [local outcomes](../handoff.md#local-move-outcomes). `wrong-cwd` checks the private record after a successful copy and wrong destination. `cancel-changed` checks the queue, CLI and record all agree.
- [x] Apply [Q20](grilling.md#q20-what-if-pi-is-busy-when-you-choose-move). Queue while busy or another move runs. Hold the queue across a disconnect. Allow cancellation while queued or copying. When ready, check the destination and stage the files. Recheck B's identity and readiness before closing. If another turn began, queue again and recopy after it ends.
  **Verified in automation and simulation, `09a0a6e`, `271e5ee`.** `src/handoff.rs`, `src/queue.rs` and `src/mover.rs` enforce the close boundary. `tests/{handoff,queue}.rs` and `tests/local-move.sh` cases `retry`, `cancel`, `cancel-copy`, `switch`, `wrong` and `replaced` exercise queue ownership, recopy and cancellation.
- [x] Close only B and wait for its pane to disappear. Refresh the final complete transcript lines. Resume B with `--session` on the VPS. Check the returned session, machine and mapped workspace. A dispatch receipt, a shell prompt or successful extraction alone cannot establish readiness.
  **Verified live, `64576c1`.** `src/mover.rs` and `pi/receipt.ts` matched B's finished source, final transcript, VPS pane, session ID, mapped cwd and runtime. `tests/parity.mjs` and `tests/receiver.mjs` check the launch and receipt in simulation. [Both live receivers](../handoff.md#live-vps-handoff) answered from their own histories and read the edit through Fabric.
- [x] Test cancel, close refusal, failed final copy, failed resume, lost receipt and failure to reopen. If close fails, do not start a second B. On confirmed post-close failure, [try the original session](reflex-notes.md#what-the-mover-counts-as-success) and distinguish recovered from recovery needed. On an ambiguous timeout, check for a late destination before starting another writer. Do not replay the last prompt.
  **Verified in automation and simulation, `09a0a6e`, `271e5ee`.** `tests/handoff.rs` drives the `src/handoff.rs` failure table including tail and reopen failure. `tests/local-move.sh` covers `refuse-close`, `failed-resume`, `late`, `ambiguous` and both cancellation points. `tests/parity.mjs` checks no prompt replay.
- [x] Run the [first dogfood check](#translate-the-linux-reflex-handoff-to-rust) on a disposable project. Put different markers in A and B's conversations and one edit on disk. Verify A's local answer before disconnecting Omarchy. Verify B's remote answer and actual file read afterward. Repeat with a busy B, then cancel a queued move. Expect one completed handoff in the busy case and none in the cancelled case.
  **Verified live, `42beb00`.** The [VPS observer](../handoff.md#handoff-with-the-desktop-link-blocked) sent both prompts after losing the desktop link. We verified A's local answer, both remote assistant replies and Fabric reads, one busy handoff and no launch on queued cancellation. `tests/local-move.sh pair`, `retry` and `cancel` cover the same boundaries with simulated Core.
- [x] Measure queue wait separately from copy time and the interval between source close and destination readiness. Count duplicate sessions and misdirected prompts. Either count above zero fails.
  **Measured in simulation, `3bd8743`.** `src/metrics.rs` separates queue, staging and confirmed close to readiness. `tests/local-move.sh pair` counts duplicate launches and `tests/{pair,receiver}.mjs` count cross-session messages at both consumers. Both counts must be zero. [Timing samples](../handoff.md#dogfood-measurements) do not prove a live handoff.

## PR 5. Match the remaining Pi session controls

- [ ] Translate the [routing decisions](reflex-notes.md#what-jev-decides) for Pi only. Preserve live matches, profile-aware resume, the pending dispatch cancellation window, stopped sessions and explicit close. Keep the same authorization checks on each entry point. Do not treat a lost link as permission to retry a prompt.
  **Deferred.** No PR 5 implementation. The move queue is not a dispatch queue.
- [ ] Replay clear, uncertain and non-Pi-only choices with fixed model answers. Exercise denied actions, a transient disconnect and a deliberate close. A refusal must cause no dispatch.
  **Deferred.** Running Reflex laws does not exercise a Connectoid router.
- [ ] Send a unique message to A with B still present. Check A receives it once and B never receives it. Resume a stopped test session and verify its actual reply before retiring the lost row.
  **Deferred.** The pair fixture is not a stopped-session or send test.
- [ ] Measure send-to-receipt time and count actual deliveries separately. A receipt without the intended consumer's response fails the live check.
  **Deferred.** No delivery metrics.

## Outside the first dogfood run

Do not wait for a new desktop UI, mobile access, continuous sync, crash failover, resource scheduling or VM provisioning. The [open questions](grilling.md#questions-to-revisit) remain open. A successful handoff does not establish recovery of running shells or Fabric tasks after a crash.
