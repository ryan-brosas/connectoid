# Connectoid grilling log

[Planning brief and current question](README.md#resume-here) · [Glossary](../../GLOSSARY.md) · [Reflex notes](reflex-notes.md)

Read the rounds in interview order. **Decided** records the owner's direction. **Cut** rules out an option. **Deferred** leaves a detail for later. **Open** means the owner has not chosen. Recommendations are not decisions.

## Round 1. Purpose and scope

### Q1. What should survive a desktop failure?

**Decided.** The long-term goal includes remote access, recovery from a saved workspace, safe failover, and distributed operation. The user wants to work without depending on one device.

**Deferred.** Recovery time, acceptable loss of recent work, and when an interrupted command can safely run again.

### Q2. Must a coordinator stay online?

**Decided.** One Linux machine must be useful without a VPS. The user raised internet outages and limited storage as reasons to avoid a mandatory remote dependency.

**Deferred.** An optional coordinator on the existing Tailscale VPS is a proposal. Neither the coordinator design nor a backup provider has been selected. See [storage constraints](reflex-notes.md#recovery-and-storage-constraints).

### Q3. Who chooses the execution environment?

**Decided.** Let a model choose among available environments. The user suggested Jev through Fabric and wants room for other decision models.

**Deferred.** Automatic cache eviction, per-machine quotas, and fallback behavior when the decision provider is offline.

### Q4. How much autonomy should the system have?

**Decided.** Focus on Pi and Pi Fabric. The user pointed to [Reflex's existing routing](reflex-notes.md#what-jev-decides) rather than asking for a new scheduler.

**Deferred.** The limits of automatic execution remain open. The user has not granted standing permission to provision paid machines, move credentials, or retry interrupted external actions.

### Scope correction after Q4

The original discussion drifted toward a new infrastructure platform. The user clarified that the main job is translating Reflex and narrowing the harness choice. Rust is the priority. TypeScript is acceptable where needed. Bend was mentioned as an option.

The working interpretation of “GDPY” is GDP Wired, which the Rust source uses. Confirm that interpretation before making it a dependency requirement.

### Q5. How should Connectoid relate to Reflex?

**Decided.** Connectoid is a new, independent Rust project. The user wants a Pi-focused rewrite and better efficiency. Performance is a goal, not a measured result.

**Cut.** Option A, maintaining another Reflex fork. The existing Linux fork already serves that purpose.

### Q5b. Can Connectoid reuse Reflex source?

**Open.** Both remaining options let Connectoid own its architecture and release schedule.

| Option | Consequence |
| --- | --- |
| B. Reuse selected components independently | Bring over useful Rust components and tests with their license notices. Choose future upstream changes individually. |
| C. Reimplement from behavior | Use Reflex as the reference for observable behavior. Write new code and verify parity independently. |

**Recommendation.** B, with a narrow rule. Design Pi-specific code independently. Reuse an isolated Rust component only if it fits without other harnesses and passes the same behavior checks.

**Question.** If the Rust rule that blocks dispatch when Jev is unsure fits unchanged, may Connectoid reuse it with attribution, or should we write our own rule?

## Round 2. Challenge assumptions

### Q6. What must the first release prove?

**Decided.** Prioritize a user-selected move of the current Pi session from Omarchy to a VPS. The user wants to continue the same conversation in the other environment, as in Reflex's machine menu.

**Assumption challenged.** The earlier question grouped restarting on the same machine with recovering elsewhere. Pi and Herdr Core already support [local resume under specific conditions](reflex-notes.md#local-resume-and-moving-to-a-vps). A planned move also needs the session and workspace on the destination.

**Deferred.** Recovery on another machine after an unexpected outage remains a long-term goal. The user did not make it a release requirement or authorize automatic failover.

#### Q6a. Why switch from Reflex?

**Working priorities.** We interpret the owner's “follow that” as support for the proposed ranking. The letters refer to the choices in this question only.

1. **B. Pi and Fabric integration.** Focus on the Pi workflow without maintaining other harnesses.
2. **E. Independence.** Own the architecture and future direction.
3. **C. Machine independence.** Recover work when the original machine is unavailable.
4. **D. Task placement.** Choose where to run work across available machines.
5. **A. Performance.** Aim for lower resource use and faster operation. Measure both against the existing workflow before claiming an improvement.

This ranks reasons to switch, not milestones. Q6 records the first workflow to prioritize.

### Q7. Where should a moved project live on the VPS?

**Decided.** Remember the approved destination folder for each project on each machine. Reuse it on later moves without asking for the same path again. The user wants to choose the VPS, not repeat setup on every handoff.

**Why.** The [installed Reflex path rule](reflex-notes.md#mounted-projects) excludes `/mnt/hdd2/projects/connectoid`. The VPS need not have the same mount. For example, the user could map that project to `~/projects/connectoid` on the VPS. This example does not approve a folder for other projects.

**Check.** Move the same project to the same VPS twice. On the second move, Pi must open the approved folder without a path prompt. A different machine must not inherit that mapping.

### Q8. What if the VPS has its own edits?

**Decided.** Combine automatic isolation (B) with assisted reconciliation (C). If the desktop and VPS have different uncommitted edits to the same file, continue the incoming session in a separate VPS workspace. Preserve the original VPS edits. Offer a merge proposal for review rather than making the user resolve the conflict before continuing.

**Why.** The user wants fewer interruptions. The earlier suggestion to pause on every conflict would block the handoff even when both versions can safely coexist. Choosing a workspace does not authorize applying a merge.

**Proposed division of work.** Connectoid detects conflicting edits and checks space without a model. Jev can choose among review options when the right action is unclear. Pi can prepare a diff and run checks in isolation. A model outage must not block a safe handoff. If there is not enough space, the proposed fallback is to pause before changing either copy.

**Check.** Give each machine a different edit to the same file. After the move, Pi sees the incoming edit in a separate workspace. The existing VPS file is unchanged. Declining a merge proposal leaves both versions intact.

### Q9. When should Pi prepare a merge proposal?

**Decided.** Use adaptive preparation (C). Let Jev judge whether a proposal is useful given the changes, available resources, and authorized model budget. Pi can prepare the proposal for review. The choice to prepare it does not authorize applying it.

**Why.** Always preparing a proposal can waste calls on work the user intends to keep separate. Always waiting for a request adds a manual step. The user wants to examine the limits before setting defaults.

### Q10. Which limit matters most?

**Decided.** Start with the existing Reflex workflow and a few safeguards against known failures. Dogfood the Pi handoff before deciding which additional rules to enforce. A project-wide GDP Wired requirement is not a prerequisite for the first usable version.

**Keep from the start.** Preserve both versions of conflicting work. Require approval to apply a merge. Do not report a successful move until the destination session is ready. Existing authorization limits still apply.

**Deferred.** No new quota, threshold, or proof requirement has been selected. Revisit a candidate rule with an observed failure, a way to reproduce it, and a check that distinguishes safe behavior from failure. The [Reflex routing example](reflex-notes.md#checking-a-call-limit) shows how to verify a narrow rule when needed.

**Proposed check.** If no background model calls remain, Connectoid should not spend a call asking Jev whether to proceed. Skip the proposal and let a safe handoff continue if the destination has enough space for isolation.

**Proposal, not a stack decision.** Rust checks the limits before each call, including the call to Jev. Jev recommends whether to prepare a proposal. Pi Fabric can start that work only if the next call also fits. GDP Wired checks the rule. It does not meter requests or grant permission. See the [one-counter experiment](reflex-notes.md#checking-a-call-limit).

Bend is an option if a custom algorithm needs its own proof. For example, a function combining two lists of file changes could prove that it reports every conflicting edit instead of silently dropping one. That would not prove the filesystem writes are safe.

### Q11. What should we record during dogfooding?

**Decided.** Collect local operational metrics automatically during dogfooding. Use the evidence to improve the app and choose future safeguards. This is a design decision. No collector is running as a result of this interview.

**What to measure.** Record the last completed stage, elapsed time, bytes transferred, retries, session resume outcome, workspace match, and whether the user overrode a model decision. A successful file copy can still leave Pi in the wrong folder. Track those outcomes separately.

**Privacy boundary.** Use predefined categories instead of raw errors. Exclude credential values, account identifiers, conversations, commands, file contents, paths, and machine names. Do not send metrics to an external service by default. Credential handling remains open. Agreeing to metrics does not authorize copying credentials.

### Q12. What if Pi needs a login on the VPS?

**Decided.** Each machine that hosts Pi needs a usable Pi environment of its own. After setup on the VPS, the user must be able to turn off the Omarchy desktop, connect directly to the VPS, and use Pi. The desktop must not be a required relay, model endpoint, or sign-in service.

**Distinction.** Starting a new Pi session on the VPS requires no desktop session. Continuing the desktop conversation requires a completed handoff or an available checkpoint. Installing Pi alone does not copy the conversation or workspace.

**Deferred.** The credential mechanism remains open. The [Reflex credential path](reflex-notes.md#session-transfer-and-provider-access) is a reference, not permission to copy credentials. Prefer a VPS sign-in that can renew without the desktop. If the destination needs a login, keep the source session available until the destination is ready.

**Check.** With Omarchy off, connect from another device and start a new Pi session on the VPS. Verify a model response and a workspace read. Repeat after restarting Pi. A login or network dependency that still requires the desktop fails the check.

### Q13. How should Connectoid set up Pi?

**Decided.** Settings manages a single Pi environment. Do not offer a harness selector for Claude, Codex, AGY, or a separate Pi Fabric entry. The owner wants to carry the working Omarchy setup to a VPS, including extensions, most skills, and the existing skill exclusions.

**Owner clarification.** Pi owns the session on Omarchy, a VPS, or a supported cloud VM. On a remote host, the Pi runtime, extensions, and configured provider connections must work without routing through Omarchy. Select an Antigravity model through Pi's `/model` picker and continue in the same conversation. The ACP bridge can use `agy` internally, but Connectoid must not switch harnesses or require a separate delegated agent to use the model. Pi Fabric remains an extension. See [the installed setup](reflex-notes.md#pi-only-settings).

**Proposed settings layout.** Group the Pi runtime and version, extensions, skills, models and providers, and machine readiness under **Pi environment**. Show a missing bridge dependency where the user enables that provider. Do not copy credentials as ordinary settings.

**Deferred.** Reusing a compatible installation versus managing a separate copy is still open. The requirement is that the user's setup works, not that each machine has the same file paths.

### Q14. Which settings should follow the user?

**Decided.** The owner's main workflow is Pi with Pi Fabric and `fabric_exec`. The owner will explore daemon improvements in Fabric separately. Connectoid should preserve the workflow when the session moves.

**Assumption challenged.** The owner asked whether Fabric's shards already coordinate the setup. The [shared daemon](reflex-notes.md#what-fabric-shares) coordinates work on one host. Its shards do not install an Omarchy extension on a VPS.

**Decided.** Detect changes to Fabric automatically. Keep the last working installation on the destination until the user approves the update. Fabric changes frequently during development, so the owner wants to know when another machine falls behind.

**Evidence to revisit.** The owner reported lower token use in a recent Deep SWE benchmark and wants more data. No result was independently verified here. Token savings are not an update requirement.

**Recommendation.** Start with one shared Pi setup for approved extensions, skill selections and exclusions, and model preferences. Let each machine override paths, tool availability, and desktop-only components. Keep credentials separate. Preview local package changes and missing dependencies before installing anything on another host.

**Proposed check.** With Omarchy off, use `fabric_exec` on the VPS to read an uncommitted edit in the mapped workspace. A selected skill and the bridge should work. An excluded skill must stay excluded. If an update references a missing desktop path, report the dependency and leave the working setup intact.

**Deferred.** Which settings to share beyond Fabric, how to handle machine-specific exceptions, and whether one approval can cover several machines.

### Q15. Which Fabric builds should Connectoid offer?

**Decided.** Support both local development builds and published releases. Use the owner's local Fabric build on Omarchy by default. Offer published releases as an explicit choice. Detect changes automatically and [ask before installing](#q14-which-settings-should-follow-the-user). Do not substitute a published release just because it has a higher version number.

**Why.** The owner develops Fabric on Omarchy. A published release can lack changes already in use there. A source edit alone does not change [the build Pi loads](reflex-notes.md#what-fabric-shares).

**Recommendation.** Offer a tested local build for approval even if the package version has not changed. Identify the exact build in the prompt. Approval for one build must not install a newer one by mistake.

**Proposed check.** Build two revisions with the same version number. Approve the first, then rebuild on Omarchy before the VPS updates. The VPS must install the approved build or ask again. Installing the second build without approval fails the check.

### Q16. Can a handoff use an older Fabric build?

**Decided.** If Connectoid has a desktop app, it should check and display the Fabric version on each connected VPS or cloud VM. The owner may rename the fork. No new name has been chosen.

**Owner preference.** The owner first favored automatic updates during handoff (C), then left compatibility checks (B) in consideration. An exact match before every move (A) was not the preference. [Q16a](#q16a-does-move-authorize-a-fabric-update) resolves how the approval rule applies to a move.

**Earlier proposal, superseded by Q16a.** Combine B and C. Check which build is installed and [which code Pi has loaded](reflex-notes.md#what-fabric-shares). If the user already approved the exact build for this destination, apply it during handoff and verify it before resuming. Otherwise, show the build and machine in one **Update and move** action. Offer **Move without updating** only when the current build supports the required workflow. Keep the source available until the destination is ready.

**Check for the earlier proposal.** Without approving an update, move a session that only needs `pi.read` through `fabric_exec` to an older build that supports it. Verify the expected edit. Repeat with a required tool that the older build lacks. The move should pause with the source session intact. Approve the update once. The VPS should load the approved build and run the required tool without another prompt.

#### Q16a. Does Move authorize a Fabric update?

**Decided.** Selecting **Move** authorizes Connectoid to install the latest local Omarchy Fabric build on the selected destination if needed. Do not ask for a second confirmation. The owner wants the destination to pick up current development changes as part of the handoff.

**Scope.** This changes [Q14](#q14-which-settings-should-follow-the-user) only for the selected handoff. Detecting a new build does not authorize installing it on other machines. Updates outside a move still require approval.

**Proposed check.** Start with two older VMs. Move to one of them. Verify that Pi on the selected VM loads the latest Omarchy build and reads the uncommitted edit through `fabric_exec` without an update prompt. The other VM must keep its original build.

### Q17. What if the latest build fails on the destination?

**Open.** The latest build can work on Omarchy but fail to load a required dependency on the VPS. Even a successful file copy does not establish that [Pi loaded the new code](reflex-notes.md#what-fabric-shares).

**Recommendation.** Keep the source session available and preserve the last working installation on the VPS. If that build supports the session, offer to continue on it instead of silently switching versions.

**Proposed check.** Make the new build fail to load on the VPS. Decline the fallback. The source session and the previous VPS installation must still work. Connectoid must not report a completed move.

**Deferred.** The owner favors compatibility but has not chosen between asking and falling back automatically. This is a Pi environment question, not a prerequisite for designing the Reflex move.

### Scope correction after Q17

**Decided.** Connectoid rewrites Reflex in Rust for Pi. The owner wants to manage several Pi sessions from one desktop and move individual sessions to VMs while others continue locally. The selected session keeps its conversation and project state. Pi Fabric is part of the environment, not the application being rewritten.

### Antigravity inside Pi

**Confirmed.** Pi-only includes Google Antigravity. The owner uses Antigravity through Pi and wants that access on the destination. Connectoid manages the Pi session, not a separate AGY terminal. The destination needs the bridge, the official CLI and a working sign-in. A direct Gemini API key alone does not meet this requirement.

**Check.** On a VPS with Omarchy offline, select an Antigravity model through `/model` and send a follow-up in the resumed Pi session. Confirm the response came through ACP. A listed model or a response from a different provider is insufficient. Check [account usage](reflex-notes.md#antigravity-account-and-usage) separately from model availability.

## Round 3. Moving individual sessions

### Q18. What moves when two sessions share a folder?

**Deferred.** The owner wants to rely on existing Fabric coordination and model behavior for now. Skip additional conflict detection and continuous sync design. This does not change [Q8's protection for existing edits](#q8-what-if-the-vps-has-its-own-edits).

**Scenario.** A and B are separate Pi conversations in the same working directory. The user moves B to a VPS. [Reflex selects one transcript but copies project files](reflex-notes.md#how-the-pi-session-travels). An uncommitted edit made during A can therefore travel with B.

**Evidence.** [Fovea's local notices](reflex-notes.md#who-reports-concurrent-changes) can flag relevant changes in a shared checkout. They do not show whether two independent machines have changed the same file. A warning about divergence and automatic file synchronization are separate choices.

**Recommendation.** Show that the folder is shared. Copy the project once at handoff and resume only B on the VPS. Keep A on Omarchy. Later edits stay on their respective machines unless the user requests another transfer or reconciliation. Continuous synchronization could overwrite independent work.

**Proposed check.** Before the move, edit a file in A. After the move, B should see that edit but not A's conversation. Change the same file differently on both machines. Neither change should overwrite the other. If B needs to see A's later edits immediately, a one-time copy does not meet the workflow.

**Question.** Should the two project copies remain independent after the move, or should Connectoid keep their files in sync?

### Q19. How should Pi use Connectoid?

**Decided.** Support both slash commands and natural language in Pi. The Connectoid extension should expose native Pi tools that `fabric_exec` can also call. Both routes should use the same Connectoid operations.

**Why.** Commands help the owner discover available actions and inspect machine status. In conversation, the owner wants to say “move this session to my VPS” without remembering a command or switching apps.

**Recommendation.** Add a small TypeScript [Pi extension](reflex-notes.md#pi-extension-entry-points). `/connectoid move` opens a destination picker for the current session. The Rust service handles the transfer and recovery, so the move can continue after the source Pi process closes. Use the same service for the desktop app.

**Proposed boundary.** Let the agent check machine readiness and prepare a move. For a conversational request, show the selected session and destination before the user chooses **Move**. That action includes the Fabric update under [Q16a](#q16a-does-move-authorize-a-fabric-update). A question about a machine must never trigger a move.

**Proposed check.** Start A and B in the same folder. Compare `/connectoid status` with “is my VPS ready?” Neither should move a session. In separate runs from B, use `/connectoid move` and “move this session to my VPS.” Verify both select B and the same VPS. After confirmation, only B should resume there. A must still answer on Omarchy.

### Q20. What if Pi is busy when you choose Move?

**Decided.** Follow [Linux Reflex](reflex-notes.md#local-resume-and-moving-to-a-vps). Queue a confirmed move while the selected session is busy or another move is running. Let the user cancel. Start the move automatically when the session is ready and no other move is running. If a new turn starts during copying, queue the move again rather than closing Pi mid-turn.

**Proposed check.** Request a move while Pi edits a file. The destination should receive the completed edit and the final tool result once. Repeat and cancel while queued. Pi should finish locally and nothing should transfer.

**Why.** The owner wants a translation of Reflex. Keep established behavior unless a Pi-specific requirement or an explicit decision changes it.

### Translation first

**Decided.** Continue reverse engineering the Linux fork and planning the Rust translation without pausing for choices Reflex already settled. The owner wants a usable handoff for dogfooding before adding new features. This sets the priority. It does not approve implementation, source reuse or an expanded release scope.

**Evidence.** The [Linux source map](reflex-notes.md#linux-behavior-to-translate) distinguishes the rail's single-session move from the machine-wide settings action. The [copy experiment](reflex-notes.md#two-disposable-homes) shows why preserving conflicting work and checking the result still matter. The [proposed sequence](translation-plan.md) keeps those checks in the first handoff.

### Prism Forge preference

**Preference.** The owner would like to use [Prism Forge](reflex-notes.md#prism-forge-build-check) if it fits. It builds Rust code. It does not replace Pi Fabric or travel with a session.

**Recommendation.** Try Forge for local builds alongside Cargo. Keep the same manifest, lockfile and checks. If the same Connectoid tests or live handoff fail with Forge but pass with Cargo, keep Cargo as the working build. No required compiler version or performance target has been chosen.

## Questions to revisit

- Which parts of a Pi session, workspace, and active Fabric task must survive a crash?
- How much unsynchronized work can the user tolerate losing? What should happen if both machines keep editing offline?
- What can run automatically, and what requires approval for spending, data access, or replay?
- Which phone interactions matter first on Android and iPhone?
