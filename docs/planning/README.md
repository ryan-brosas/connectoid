# Connectoid planning brief

[Project home](../../README.md) · [Glossary](../../GLOSSARY.md) · [Grilling log](grilling.md) · [Reflex notes](reflex-notes.md)

## Resume here

**Next: verify the selected VPS before the live handoff.** The [translation checklist](translation-plan.md#reading-the-checklist) separates local proof from live acceptance. A confirmed move now stages and exercises the selected Omarchy Fabric build in disposable tests. The [read-only VPS check](../handoff.md#selected-destination-checks) still reports `update_needed`. It did not install anything.

Get approval for the disposable VPS workspace before transferring anything. `/home/utopia/connectoid-dogfood` was unused at inspection. Verify model access there and confirm Move once in B. Check the [local outcome record](../handoff.md#local-move-outcomes) during the [A/B, busy and cancellation checks](translation-plan.md#pr-4-move-b-and-recover-if-it-fails). Agree on the Omarchy disconnect before testing offline behavior. PR 5 waits for that proof. [Q17](grilling.md#q17-what-if-the-latest-build-fails-on-the-destination) remains open.

The [reference checks](reflex-notes.md#reference-checks-to-rerun) passed, but the [two-home experiment](reflex-notes.md#two-disposable-homes) reproduced an overwrite and a missing file after a successful `sync`. Preserve the queue and recovery behavior. Apply Q8 and Q10 before closing the original Pi session.

1. **Last decision:** [Q20. What if Pi is busy when you choose Move?](grilling.md#q20-what-if-pi-is-busy-when-you-choose-move) Keep Reflex's automatic queue. Check the Linux reference before raising new design questions.
2. **Before importing code:** [Q5b. Can Connectoid reuse Reflex source?](grilling.md#q5b-can-connectoid-reuse-reflex-source) remains open. It does not block behavior comparisons or planning.
3. **Later:** [Questions to revisit](grilling.md#questions-to-revisit) cover what to save, offline conflicts, permissions, and mobile use.

## The workflow we want

Connectoid is a Rust rewrite of Reflex for Pi. [The first workflow](grilling.md#q6-what-must-the-first-release-prove) starts with several Pi sessions on Omarchy. Pick one, choose **Move** and select a VPS. Continue the same conversation there with its project files and uncommitted edits. The other sessions keep running on Omarchy.

[Reflex selects one session and copies its project separately](reflex-notes.md#how-the-pi-session-travels). Moving one session does not mean moving every session in that folder. Sending a build to a VM without moving the conversation, answering from a phone, and recovering after a desktop failure are longer-term goals.

## Agreed direction

| Area | Decision | Reasoning |
| --- | --- | --- |
| Scope | Rewrite Reflex in Rust for Pi. Manage machines and individual sessions. Leave Pi Fabric development in its own project. | [Scope correction](grilling.md#scope-correction-after-q17) |
| Independence | Build a new project. Keep the maintained Reflex fork separate. | [Q5](grilling.md#q5-how-should-connectoid-relate-to-reflex) |
| Implementation | Prioritize Rust. Use TypeScript where Pi integration needs it. Bend remains optional. | [Scope correction](grilling.md#scope-correction-after-q4) |
| Native Pi access | Support slash commands and natural-language requests. Expose the same Connectoid operations as native Pi tools callable through `fabric_exec`. | [Q19](grilling.md#q19-how-should-pi-use-connectoid) |
| Harness | Pi is the only harness Connectoid manages. Switching models keeps the Pi session. | [Q13](grilling.md#q13-how-should-connectoid-set-up-pi) |
| Antigravity in Pi | Include `pi-antigravity-bridge` and the official `agy` CLI in the Pi environment on each supported host. Select an Antigravity model with `/model`. The bridge uses `agy acp` with the CLI's own sign-in. | [AGY clarification](grilling.md#antigravity-inside-pi) |
| Main workflow | Use Pi Fabric and `fabric_exec` inside Pi. A move should preserve that workflow on the destination. | [Q14](grilling.md#q14-which-settings-should-follow-the-user) |
| Fabric updates | Use the local Omarchy build by default. Offer published releases as an option. Detect changes automatically. Outside a handoff, ask before installing. | [Q14](grilling.md#q14-which-settings-should-follow-the-user), [Q15](grilling.md#q15-which-fabric-builds-should-connectoid-offer) |
| Updates during handoff | **Move** automatically updates the selected destination to the latest Omarchy Fabric build if needed. No second prompt. | [Q16a](grilling.md#q16a-does-move-authorize-a-fabric-update) |
| Desktop version check | If there is a desktop app, show the Fabric version on each connected VPS or cloud VM. The fork may change names. | [Q16](grilling.md#q16-can-a-handoff-use-an-older-fabric-build) |
| Machines | Start with one Linux machine. Additional hosts should add capacity without becoming mandatory. | [Q2](grilling.md#q2-must-a-coordinator-stay-online) |
| Independent Pi access | Each supported VPS or cloud VM runs its own Pi environment. A user can connect to that host and use Pi with Omarchy powered off. | [Q12](grilling.md#q12-what-if-pi-needs-a-login-on-the-vps) |
| Path mapping | Remember each project's approved folder per machine. Reuse it on subsequent moves. | [Q7](grilling.md#q7-where-should-a-moved-project-live-on-the-vps) |
| Conflicting edits | Continue in a separate workspace and offer assisted reconciliation. Preserve both versions until the user reviews the proposed merge. | [Q8](grilling.md#q8-what-if-the-vps-has-its-own-edits) |
| Merge proposals | Let Jev decide when preparation is worthwhile within authorized limits. Applying a proposal still requires approval. | [Q9](grilling.md#q9-when-should-pi-prepare-a-merge-proposal) |
| Safeguards | Protect work and require merge approval from the start. Use dogfooding evidence to choose further rules and proof targets. | [Q10](grilling.md#q10-which-limit-matters-most) |
| Dogfooding | Collect local operational metrics automatically. Keep credentials and session content out of the records. | [Q11](grilling.md#q11-what-should-we-record-during-dogfooding) |
| Placement | Let a decision model such as Jev choose among eligible environments. | [Q3](grilling.md#q3-who-chooses-the-execution-environment) |
| Continuity | Work toward remote access, recovery, safe failover, and distributed operation. | [Q1](grilling.md#q1-what-should-survive-a-desktop-failure) |

## Constraints

- A conversation alone cannot restore uncommitted edits. A project copy alone cannot resume the conversation.
- Routing a message to a terminal and placing a build on a machine are separate decisions.
- A model preference does not authorize a new VM, a charge, or a credential transfer.
- Local tools can work offline. Remote machines and hosted models still need a network path.

## Proposed checks

These Connectoid scenarios have not been run. The [proposed order](translation-plan.md#landing-order) does not turn every scenario into a first-release requirement.

| Scenario | Action | Pass condition |
| --- | --- | --- |
| Native Pi access | Compare `/connectoid status` with a conversational readiness check. Request the same move by command and in conversation in separate runs. | Both status checks leave the sessions in place. Both move requests identify the same session and destination, and each confirmed request starts just one handoff. |
| Selective move | Run Pi sessions A and B on Omarchy. Move B to the VPS and send a follow-up to each session. | A answers locally. B answers on the VPS with the same conversation history and workspace edit. Neither session receives the other's message. |
| Pi-only routing | Compare the Linux fork and Connectoid with the same request and fixed model answer. Include a live Pi terminal, an unrelated non-Pi terminal, and an earlier Pi conversation. | A clear Pi match receives the request once. An uncertain choice sends nothing. A non-Pi terminal never receives the request, even if it is the only match. |
| Independent VPS access | Power off Omarchy after setup. Connect to the VPS from another device and start a fresh Pi session. | Pi answers a prompt and reads a local project file without using the desktop. A terminal prompt alone is insufficient. |
| Pi setup on a fresh host | With Omarchy off, connect to a configured VPS or cloud VM. Use a selected skill and read a local file through `fabric_exec` in Pi. Select an Antigravity model through `/model` and send a follow-up. | The response arrives in the same Pi session and workspace through ACP. No standalone AGY session or delegation tool is required. |
| Desktop version check | Connect two hosts that report the same version number but run different builds. Rebuild one without reloading Pi, then disconnect it. | Distinguish the builds, flag the pending reload, and mark the disconnected host's information as last known. A renamed fork still maps to the right project. |
| Update during handoff | Start with two VMs on an older build. Select **Move** for one VM. | Only that VM updates. Pi loads the latest Omarchy build and reads the transferred edit through `fabric_exec` without another approval prompt. |
| Fabric update outside a handoff | Detect a local Omarchy build that includes a fix missing from the published release. Defer the update, then approve it for the VPS. | Before approval, the VPS still runs the previous build. After a successful update, verify the approved build is running and use `fabric_exec` to read a workspace file. |
| Planned handoff | Select the VPS for a Pi session with an uncommitted edit. After the move, disconnect the desktop and send a follow-up. | Pi on the VPS answers in the same conversation. A `pi.read` call through `fabric_exec` returns the uncommitted edit from the mapped workspace. A failed transfer must not report success. |
| Repeat handoff | Approve a VPS folder, move the project, then repeat the move to that VPS with no conflicting edits. | The second move skips the folder prompt. Pi uses the approved working directory. Another machine does not inherit that choice. |
| Local metrics | Simulate a successful copy followed by a workspace mismatch. Include a fake secret in the failure message. | The summary distinguishes the two outcomes and contains only approved fields. No fake secret, raw error, or path appears in the record. |
| Conflicting handoff | Edit the same file differently on the desktop and VPS. Move the session, then decline the merge proposal. | Pi continues in an isolated workspace with the desktop edit. The original VPS edit remains intact. |
| Crash recovery | Save a checkpoint on another machine. Disconnect the desktop without a handoff. | The second machine restores the conversation and edit from that checkpoint. Newer work remains unconfirmed. Reopening the session does not prove a command finished. |
