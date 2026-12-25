# Reflex and storage notes

[Planning brief](README.md) · [Grilling log](grilling.md) · [Glossary](../../GLOSSARY.md)

These are observations from the design interviews, not decisions about Connectoid. Paths below are relative to the named source checkout. The sibling checkouts are local references, not required project dependencies.

## Two different Reflex baselines

| Source | Revision | Evidence |
| --- | --- | --- |
| `../reflex` | `69e00a8a` | The running Linux daemon matched this checkout's `build/reflexd-linux-x64` byte for byte during inspection. `daemon/package.json` builds that target from TypeScript with Bun. |
| `../reflex/.pi/fabric/worktrees/sync-upstream` | `d8005554` on `sync/upstream-v0.1.323` | This separate worktree contains a Rust daemon. Its build artifact differed from the running binary. Its presence does not establish behavior parity. |

Use `git rev-parse HEAD` and `git status --short` in each checkout before comparing behavior. A worktree can contain edits beyond its recorded revision, or disappear entirely. The Rust reference has an MIT license. Preserve its copyright and permission notice if reusing substantial portions.

## Linux behavior to translate

The [translation plan](translation-plan.md) uses `../reflex` at `0c7840be` for behavior. The separate Rust worktree at `de76796a` is a source comparison. Both checkouts were clean. These revisions identify the code inspected, not a new check of the installed daemon.

### Existing machines and Pi sessions

| Operation | Linux source at `0c7840be` | Observable result |
| --- | --- | --- |
| Add an existing VPS | `linux/bin/reflex:48`, `linux/bin/reflex-machine-add:117–192`, `linux/bin/reflex-machines.sh:80–112` | Adding an SSH host, seeing it connected in `hc machine ls --json`, and indexing its folders are separate steps. A slow connection can delay the scan. This path does not provision a VM. |
| Find the selected conversation | `daemon/src/hc.ts:122–134,220–269`, `linux/bin/reflex-move:476–515` | `terminal.list` supplies a pane, status, working directory and labels. Pi uses `reflex.session` and `reflex.profile`. The PID fallback is for Claude. Move refuses a missing session or folder rather than choosing the newest conversation in that folder. |
| Start or resume | `daemon/src/main.ts:849–899,2719`, `daemon/src/hc.ts:441,527`, `daemon/src/route.ts:534–540` | A new Core Pi launch gets `--session-id` and a fresh ID. A resume keeps the profile and uses `--session` with an ID or path. `--fork` and `--continue` do different jobs. |
| Keep a busy session visible | `integrations/pi/reflex-shells.ts:42–70`, `daemon/src/main.ts:1051,1168,2728–2746` | When installed, the Pi integration records running background shells by session. A matching shell can turn an idle or finished row into `working`. Pi Fabric `b6b18c0a` documents the event in `docs/background-tasks.md:71`. It reports activity, not transferable process state. |
| Lose a link | `daemon/src/main.ts:2755–2824`, `daemon/src/hc.ts:287–332` | A connected remote host that suddenly reports no terminals gets a 90-second hold. A down or paused host can retain its rows. A deliberate close is different. A failed Core poll has a separate 90-poll limit. A held row is not evidence that the machine can take a move. |

### Actions and the Linux rail

- `linux/plugin/reflex.rail/Service.qml:1475–1586` looks up folders and candidates, sends text to a pane with `/api/send`, and starts a session with `/api/spawn`. `daemon/src/main.ts:1290–1299,1812–1839,2045–2051` distinguishes a choice from a dispatch. An uncertain route can post choices without sending. A dispatch ID means queued. `/api/cancel` addresses a pending dispatch, not a running file copy.
- The rail watches `/ws/state` and polls `/api/stopped` separately. `Service.qml:2091–2146` watches a stopped session's resume before forgetting the lost pane. `Rail.js:3782–3826` freezes the move queue during disconnect or a held snapshot. Once state is trustworthy, it starts at most one ready move and drops ineligible panes. Dismissal can cancel copying, not closing or starting.
- `Service.qml:4103` runs `reflex-move PANE --to MACHINE`. In contrast, `linux/bin/reflex-actions:570–573` runs `reflex-move --machine FROM --to TO`. **The settings action named `move` moves a machine's sessions. It is the wrong entry point for Move this session.**
- `daemon/src/main.ts:2383–2398` checks authentication except for health and pairing. Cookie-authenticated writes also need the same origin. `daemon/src/settings-store.ts:235` checks the peer, Host and proxy headers for desktop-only writes. `daemon/src/action-queue.ts:114,179` does not mark every action desktop-only. A connected machine alone does not grant authority.

### What the Rust tree covers

At `de76796a`, `daemon/native/src/terminal.rs:667–836` builds Pi launch arguments and calls `terminal.run`. `replies.rs:165,431,1041` covers session folders, files and profile fixtures. `routing.rs:499,555` checks uncertain selections. These are candidates for comparison under [Q5b](grilling.md#q5b-can-connectoid-reuse-reflex-source), not approved imports.

`daemon/native/src/actions.rs:107,202,231` validates the machine move action. `linux/bin/reflex-actions:572` still calls the shell mover. Translating the Rust daemon alone would omit the single-session copy, close and recovery sequence. The worktree's `LICENSE` is MIT, copyright 2026 Tom Nguyen.

## Pi-only settings

Reflex at `0c7840be` exposes a default harness and a list of choices in `linux/bin/reflex-settings`. The web client in `web/app.js` uses them in Settings and when starting a session. [Connectoid's Q13 decision](grilling.md#q13-how-should-connectoid-set-up-pi) replaces that choice with management of one Pi environment.

The observed Pi configuration references Pi Fabric and `pi-antigravity-bridge` by local path under `/mnt/hdd2/projects`. It also excludes some skills. The bridge checkout at `../pi-extensions` had local edits to `packages/pi-antigravity-bridge/src/runtime.ts` and its tests beyond revision `be9b49c`. A matching package version alone does not establish equivalent behavior.

In `packages/pi-antigravity-bridge` at `be9b49c`, `extensions/index.ts:1113` registers the Antigravity model provider. Lines 1158–1168 separately register `AskAntigravity` when `askTool` is true. Setting `askTool` to `false` skips that delegation tool without removing the provider. It does not eliminate the need for `agy` or provider authentication. `docs/ENGINES.md` describes those prerequisites. Headless sessions do not install a missing CLI automatically. This is a source check, not a live VPS test or a change to the owner's settings.

### Antigravity account and usage

At `../pi-extensions` revision `99a0b00`, `packages/pi-antigravity-bridge/docs/ENGINES.md` describes the default `agy acp` connection. `extensions/index.ts:2438` handles `/agy quota` in Pi. `src/usage.ts` queries the signed-in CLI's `/usage` report. The bridge was configured locally and `agy` was on the path. No live account limit or remote sign-in was checked.

[Google's ACP guide](https://antigravity.google/docs/ide/extensions/acp/) describes running the agent through the CLI. [Google's FAQ](https://antigravity.google/docs/faq/) permits supported interfaces to the unmodified runtime but excludes using it as a raw model proxy. ACP does not grant a separate quota. The reported monthly figure is unverified.

## What Fabric shares

The local `../pi-fabric` checkout was at `b6b18c0a` with edits to the shard and extension bridge. The checks below used the working tree and the installed `0.149.7` build. They did not use a VPS.

**What Pi loads.** `package.json:157` names `dist/extension-bootstrap.js` as Fabric's Pi extension. `AGENTS.md` distinguishes source tests from the compiled files that Pi loads. An edit in `src/` and a successful build are different events. See [Q15](grilling.md#q15-which-fabric-builds-should-connectoid-offer).

**Local coordination.** In `src/daemon/server.ts:3044–3195`, the coordinator assigns new conversations to shards and looks up the owning shard for later turns. A shard holds many conversations. Shard zero runs in the coordinator. Despite its name, `spawnRemoteShard` at line 757 starts a local child process with `fork`. The daemon does not treat a VPS as another shard.

**Pi setup.** `src/daemon/extension-classifier.ts:417` looks for extensions in the local agent and project directories. `src/daemon/model-failover.ts:136` resolves skills from local folders and extension paths. In a check with one project and two temporary agent directories, the built classifier found a test provider only in the first directory. It found the provider in the second after a local install there.

**Execution.** Pi registers `fabric_exec` in `src/extension.ts`. The daemon also provides it in `src/daemon/shard.ts:1309`. The configured `herdr-core` transport does not use the shared daemon for ordinary agent launches. The built `shouldUseSharedDaemon` check accepted `process` and `auto` but rejected `herdr-core` for the same eligible `pi-durable` run. The presence of `fabric_exec` alone does not tell us where a session runs.

**Local checks.** The `runs fabric_exec` test in `tests/shared-daemon.test.ts` passed. The parent received both file contents and a child agent's answer. Separately, one run of `scripts/benchmark-shared-daemon.mjs --agents 1000 --shards 8 --concurrency 64 --baseline 0` completed 1,000 distinct conversations under a 1 GiB Linux memory limit with swap disabled. Each mock reply matched its prompt. The test group peaked at 273.2 MiB. All eight shards ran in one process, with at most 64 turns in flight. This did not measure 1,000 simultaneous tool calls, real model requests, or the memory needed by a whole VPS.

**Installed and running code.** At `b6b18c0a`, `src/build-identity.ts` compares the extension entry and lazy runtime files that Pi loaded with the copies on disk. `src/providers/prewalk-provider.ts:134` exposes this comparison through `prewalk.status` when available. Both files matched in the local Pi session. The `reports loaded versus current-disk runtime identity` test in `tests/prewalk-provider.test.ts` also passed after simulating a rebuild. These checks do not identify the whole package or query a remote host.

**Fork names.** `src/daemon/protocol.ts:883` looks for the package name `pi-fabric` when computing the daemon build tag. A future rename could affect that lookup. For the [proposed desktop check](grilling.md#q16-can-a-handoff-use-an-older-fabric-build), track the fork independently of its display name and compare builds as well as version numbers.

**Readiness.** During inspection, `pi-fabric daemon status` reported no daemon even though the user service held an open socket and shard database. The CLI and service used different build tags in their socket paths. See `src/daemon/protocol.ts:914` and `src/daemon/client.ts:214`. Check the [actual Pi workflow](grilling.md#q14-which-settings-should-follow-the-user) on the destination rather than relying on process status.

## Prism Forge build check

[Prism Forge](https://forge.prismsdk.dev/) wraps Cargo and supplies a Rust compiler backend and build cache. It does not manage sessions. [Fabric PR 562](https://github.com/fabric-runtime/pi-fabric/pull/562) used Forge for the native terminal and execution helper. Version `0.154.2` at `a33a71be` selected it in `scripts/rust-builder.mjs`. [Version 0.154.3](https://github.com/fabric-runtime/pi-fabric/commit/da33bf1852f9adc29e4a7c9436a2f0303f08d223) removed that selection and the `1.100.1` pin. Its `scripts/build-native-proxy.mjs` uses Cargo for host builds and `cargo-portable` for the six targets. The owner's local `b6b18c0a` still has C helpers. These are different builds.

**Local compatibility check.** On Linux x86-64, two clean temporary copies of `native/` from `da33bf18` used the same lockfile and Rust `1.100.1`. Cargo and Prism Forge `0.2.3` each passed the same six host tests and produced a release ELF executable. Forge ran without store reuse or LLVM fallback. This tested the upstream crate, not Connectoid, Rust `1.101.0`, cross-compilation or speed.

To repeat, run `git archive da33bf18 native` in `../pi-fabric` and extract it into two empty directories. Run each pair in its own `native/` folder with `RUSTUP_TOOLCHAIN=1.100.1` exported and the locked crates cached locally.

```sh
cargo test --locked --offline
cargo build --release --locked --offline

~/.forge/bin/rforge test --no-store --no-llvm-fallback --locked --offline
~/.forge/bin/rforge build --no-store --no-llvm-fallback --release --locked --offline
```

## What Jev decides

In the Linux checkout, `linux/plugin/reflex.rail/Service.qml` sends the Ask request to `/api/candidates`. In `daemon/src/main.ts`, `candidates` scopes the choices and calls the decision provider. `daemon/src/route.ts` defines three questions:

| Question | Choice |
| --- | --- |
| `target` | An existing terminal or a new session |
| `folder` | A project folder for a new session |
| `resume` | An earlier conversation or none |

The Rust worktree implements those questions in `daemon/native/src/routing.rs`. Its `Select` rule uses GDP Wired to reject unknown or uncertain targets and protect a live match. `daemon/native/src/gate/decision.rs` invokes `jev-fabric`. `daemon/native/src/capabilities.rs` lists both `pi` and `pi-fabric` for cross-machine use.

The inspected questions do not rank machines by free RAM, GPU, or disk. Reflex can route to a terminal on a machine without comparing spare capacity. Treat resource-based placement as a separate proposal.

## Checking a call limit

**Reflex precedent.** At Rust revision `f4c99883`, `daemon/native/src/routing.rs:14` declares the law that uncertain advice cannot dispatch. `Select::run` at line 499 applies the rule. The test at line 556 calls `prove_decision`. The running program evaluates a rule, not a proof search on each request.

**Connectoid experiment, not shipped behavior.** The local GDP Wired `prove` and `why_not` tools checked a proposed model for [Q10](grilling.md#q10-which-limit-matters-most). One counter starts at zero. The cap is a fixed nonnegative integer. Each step requests one admission. A refusal leaves the counter unchanged. There are no other inputs or preconditions. The law is `admitted <= cap`.

| Condition for adding one admission | Result | GDP Wired revision |
| --- | --- | --- |
| `admitted < cap` | Checked inductive proof. | `3893f045407fe4bef6133fbb019095f23e4573a78075c5c18985947ad5a02ee8` |
| `admitted <= cap` | Reachable counterexample. With a cap of zero, the first request increases the count from zero to one. | `fc7f25093b7fdd40e1dcc6d8b665e99cc4043895f700639b07527594c7dbf611` |

This proves a rule for one sequential counter. It does not prove that a real provider counts retries, that two machines share a budget safely, or that a call cap bounds cost. No Bend proof was run.

## Local resume and moving to a VPS

The following checks used Linux Reflex `0c7840be` and Herdr Core `0.1.23`. The change since `69e00a8a` affected context and gate handling, not the move helper. The installed Linux wrapper, move helper, and underlying sync script matched this checkout.

- **Reattach.** Reflex uses Herdr Core terminals. `hc attach` reconnects to a running terminal on its host.
- **Resume locally.** According to `hc --skill`, a kept terminal can recover after host shutdown when the host returns. Pi's `ProgramResumeReporter` can supply an OSC 7577 resume command for a saved session. Without that command a kept terminal can fall back to a shell. This does not copy files to a VPS.
- **Move.** The Omarchy menu in `linux/plugin/reflex.rail/BarWidget.qml` calls `Service.qml` to move an agent. `linux/bin/reflex-move` queues busy turns, copies the project and conversation, closes the source, refreshes the conversation copy, and requests a destination resume. It checks for the session there and attempts to reopen the original on a failed resume. In `daemon/src/route.ts`, `resumeArgs` uses `--session` for a Pi resume rather than `--fork`.

**Busy sessions.** At `0c7840be`, `linux/plugin/reflex.rail/Rail.js:3561` treats `idle`, `done`, and `finished` as ready. `Service.qml:4050–4136` queues by pane and destination, starts one ready move at a time, and supports cancellation. `linux/bin/reflex-move:516–522,600–620` checks readiness before copying and again before closing. All four `move:` tests in `linux/plugin/reflex.rail/tests/rail.test.mjs` passed.

`sh linux/tests/test-move.sh` passed against the real helper with a temporary home, simulated daemon, and stubbed copies. It did not exercise a live VPS, host shutdown, or the actual file transfer.

## How the Pi session travels

At `0c7840be`, the Linux helper transfers the workspace and the Pi conversation separately. The conversation is a saved record, not a copy of a running process.

**Selection.** `linux/plugin/reflex.rail/Service.qml:4066` passes one pane and destination to `reflex-move`. `linux/bin/reflex-move:475` looks up that pane's session and working directory. A machine-wide move uses a separate `--machine` action.

**Shared folders.** `linux/bin/reflex-move:543` passes the working directory to `sync`. In a Git project, `scripts/reflex.sh:1129–1164` finds the repository root and includes tracked files, untracked files that Git does not ignore, and `.git`. It does not filter edits by conversation. This explains the [shared-folder question](grilling.md#q18-what-moves-when-two-sessions-share-a-folder).

1. `scripts/reflex.sh:1437` resolves the destination working directory and the profile's session store. The Pi branch at `:1475` locates one JSONL transcript by path or session ID. `pi_dir` derives the destination session folder from the destination working directory.
2. `send_log` at `:1379` sends complete lines. When the previous copy still matches its checks, it sends the newly completed lines. Otherwise it resends the file. `recwd` at `:1347` translates working directories under the source home, not arbitrary mount points. This step does not install extensions or migrate live Fabric tasks.
3. `linux/bin/reflex-move:653` requests a resume on the destination. `daemon/src/main.ts:2045` queues it. The Herdr Core path at `:875` uses `Hc.run` with the arguments from `daemon/src/route.ts:540`. A session ID stays the same. A file path becomes the destination path.

**Local check.** With two synthetic headers, the installed Pi `SessionManager.open` used the saved working directory even when launched in the destination folder. `getMissingSessionCwdIssue` flagged the absent source path. A header with the destination path kept the session ID and passed that check. This tested local session loading, not a live VPS transfer.

**After the project copy.** At `0c7840be`, `linux/bin/reflex-move:628–643` closes the selected pane and refreshes the conversation, not the project files. Its `flock` at line 224 protects move status. `daemon/src/main.ts:534` subscribes to Herdr Core lifecycle events. None of these steps monitors edits in two independent project copies.

### What the mover counts as success

`linux/bin/reflex-move:335–375,628–679` waits for the source pane to disappear, refreshes the transcript, then requests the destination resume. It looks for the returned session value on the requested machine with a valid pane. A matching failed dispatch receipt can stop the wait early. This check does not ask Pi to read the workspace.

If the final copy or destination resume fails, `back_here` at line 443 requests the original session and profile on the source. It excludes the old pane when checking recovery. If no replacement appears, the helper directs the user to Recent sessions. Neither result counts as a move. A timeout alone cannot rule out a late destination start.

### Two disposable homes

At `0c7840be` the real `scripts/reflex.sh sync` and `session` commands ran with two temporary homes. Only `hc exec` was replaced. It ran the same shell command locally with the second home. No daemon, network, model or live session participated.

| Input | Observed on the second side |
| --- | --- |
| Git folder with a modified tracked file, an untracked file and an ignored file | The index, edit and untracked file arrived. The ignored file did not. |
| A different edit already at the destination path | Extraction overwrote the destination edit. [Q8](grilling.md#q8-what-if-the-vps-has-its-own-edits) requires isolation instead. |
| A required file named `blocked` facing a nonempty directory of that name | `sync` returned zero. The directory and its child remained. The required file never arrived. `unpack` at `scripts/reflex.sh:1234` suppresses extraction errors. Check the actual files before closing Pi. |
| Two synthetic Pi transcripts in one folder, B selected by ID with an unfinished JSONL line | Only B arrived. Its ID stayed the same and the header named the destination folder. The partial line was absent. After completing that line and refreshing twice, it appeared exactly once. |

### Reference checks to rerun

Run from `../reflex` at `0c7840be`. All five shell checks and 48 selected Bun tests passed. The shell mover test stubs the copy commands. The two-home experiment above exercised them separately. Neither test exercised a live handoff.

```sh
sh linux/tests/test-move.sh
sh linux/tests/test-machine-add.sh
sh linux/tests/test-machines.sh
sh linux/tests/test-machines-ui.sh
sh scripts/test-session-folders.sh

bun test linux/plugin/reflex.rail/tests/rail.test.mjs -t '^(move|resume):'
bun test linux/plugin/reflex.rail/tests/ask.test.mjs -t '^(reflexd offline|a start|a machine token|a resume that fails|config:|/resume with reflexd down|a pending resume)'

cd daemon
env -u REFLEX_GATE_MODE -u REFLEX_GATE_SHADOW -u REFLEX_GATE_AWAY \
  bun test tests/profiles.test.ts tests/laws.test.ts \
  -t '^(resume arguments:|routing: a resume|unsure_target_never_acts|unsure_resume_changes_nothing)'
env -u REFLEX_GATE_MODE -u REFLEX_GATE_SHADOW -u REFLEX_GATE_AWAY \
  bun test tests/pause-preserve.test.ts tests/stopped-signal.test.ts tests/core-events-7577.test.ts
env -u REFLEX_GATE_MODE -u REFLEX_GATE_SHADOW -u REFLEX_GATE_AWAY \
  bun test tests/settings-store.test.ts tests/action-queue.test.ts
```

## Who reports concurrent changes

The message “Repository structure changed” comes from Pi Fovea. The installed `pi-fovea` 0.33.3 and `../pi-fovea` at `9609428` matched byte for byte in `src/index.ts`, `src/core/provenance.ts`, `src/core/sync.ts`, and `src/core/autosync.ts`.

- `src/index.ts:568–630` records the contents before and after observed edits as file hashes. It requests a background comparison at prompt start and turn end. Reading a relevant file can be enough to receive a notice. Two writers are not required.
- `src/core/provenance.ts:49–55,214–260` uses a local temporary journal keyed by project path and session. It matches the previous and current file contents to recorded changes. Without a match, the source is unknown.
- `src/core/sync.ts:814–885` filters for meaningful changes. `src/core/autosync.ts:60–71,197–207` sends a confirmed other-session change with `nextTurn`. Other relevant changes can steer an active run. Neither path locks a file or proves a conflict.

Pi Fabric at `b6b18c0a` reports peers joining and leaving in `src/topology/peer-presence.ts`. Pi Contour 0.5.2 reviews a patch at a checkpoint. Ten focused Fovea tests and three Fabric tests passed. The Fovea test checked delivery to Pi's message API, not a network transfer. A separate VPS checkout does not share the desktop's journal or later edits.

## Pi extension entry points

The installed Pi `1.11.0` documentation in `docs/extensions.md` lists `ctx.sessionManager.getSessionId()` and `getCwd()` at line 1205, `ctx.ui.select()` at line 1456, `pi.registerTool()` at line 1582 and `pi.registerCommand()` at line 1754. These let an extension identify the current conversation independently of its folder and offer a destination picker. This supports the [Q19 proposal](grilling.md#q19-how-should-pi-use-connectoid). No extension or live handoff was tested.

## Session transfer and provider access

In `../reflex` at `0c7840be`, `scripts/reflex.sh:1475` copies the Pi conversation. A separate `creds` path at `:1235` handles logins for eligible machines. At `:1256` it distinguishes Pi credentials held by `reflex-keys` from files it can copy. A successful transcript transfer therefore does not establish that a provider will work after the desktop shuts down.

The installed Pi `docs/providers.md` describes provider sign-in through `/login` and environment-based access. Neither requires the same credential file on every machine. The [independence check](grilling.md#q12-what-if-pi-needs-a-login-on-the-vps) must also cover a model endpoint or credential refresh service that might run only on the desktop.

## Mounted projects

`scripts/reflex.sh` maps folders under the source home to the destination home. Its `where` function also accepts temporary paths, but rejects `/mnt/hdd2/projects/connectoid`. The move helper calls `sync` with the project's working directory. The default Linux path rule therefore blocks this project before transfer. This finding comes from the installed script, not a live move.

`unpack` extracts into the destination folder. Treat overlapping edits as a conflict risk. See [Q7](grilling.md#q7-where-should-a-moved-project-live-on-the-vps) for the Connectoid mapping decision and [Q8](grilling.md#q8-what-if-the-vps-has-its-own-edits) for the conflict-handling decision.

## Recovery and storage constraints

- Pi records a working directory with each conversation. A restore test must check the directory mapping and actual files, including uncommitted work and local-only commits.
- The user reported **30 GB available** on Codex Cloud, correcting the earlier estimate. This is not a measured quota. [OpenAI's cloud task documentation](https://help.openai.com/en/articles/20001545-using-codex-cloud) describes recoverable task state, not a permanent server guarantee.
- In the Rust worktree, Git-visible files totaled about 50 MB. Git-ignored `target` directories occupied about 19.2 GB. These are decimal units from one local checkout, not requirements for every VM. Rebuild generated output instead of replicating it by default. Do not assume every ignored file is disposable.

To repeat the size comparison, run these read-only commands from the Rust worktree on Linux. The first reports apparent file bytes. The second reports allocated bytes for ignored `target` directories.

```sh
git ls-files -co --exclude-standard -z | du --files0-from=- -cb | tail -1
find . -type d -name target -prune -print0 | git check-ignore -z --stdin | du --files0-from=- -csB1 | tail -1
```

## Options discussed, not selected

Keep source history in Git. For encrypted checkpoints, evaluate [Restic through rclone](https://restic.readthedocs.io/en/stable/030_preparing_a_new_repo.html#other-services) with Google Drive. [GitHub advises against using Git as a general backup tool](https://docs.github.com/en/repositories/working-with-files/managing-large-files/about-large-files-on-github). Test a restore before trusting any backup.

The existing VPS is on Tailscale. [A coordination outage](https://tailscale.com/docs/reference/coordination-server-down) differs from losing the internet connection itself. An offline machine cannot reach a remote peer without another network path.
