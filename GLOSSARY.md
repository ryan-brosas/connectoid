# Connectoid glossary

The project owner has the final say on terminology. These definitions describe the [design discussion](docs/planning/grilling.md), not a list of shipped features.

## Project and tools

**Connectoid** is an independent Rust rewrite of Reflex for Pi on Linux, starting with Omarchy. It manages machines and Pi sessions. Pi Fabric remains an extension inside Pi.

**Reflex** is the reference for how the existing Linux workflow behaves. Whether Connectoid will reuse any of its Rust source [remains open](docs/planning/grilling.md#q5b-can-connectoid-reuse-reflex-source).

**Pi** is the coding harness that manages the conversation, tools, and extensions. Choosing Pi does not lock the user into one coding model.

**Connectoid extension** is the planned Pi interface for managing machines and moving sessions. A user can choose a slash command or ask Pi to call a Connectoid tool. The same tools should be available through `fabric_exec`.

**Pi Fabric** is the Pi extension that coordinates tools, tasks, and agents. In this project, **Fabric** alone means Pi Fabric.

**`fabric_exec`** is the Pi Fabric tool that runs a program inside a Pi session. For example, the program can read a workspace file with `pi.read` and ask a child agent to review it.

**Model provider** makes models available to Pi. Choosing an Antigravity model changes which model answers in the Pi session, not which harness manages it.

**Antigravity (AGY)** is Google's coding agent. Connectoid includes the official `agy` CLI and `pi-antigravity-bridge` in the Pi environment. The user selects an Antigravity model inside Pi rather than opening a separate AGY session in Connectoid.

**Agent Client Protocol (ACP)** connects a client to an agent. The Antigravity bridge uses `agy acp` to run the agent from Pi.

**Jev** is a decision model that can choose among supplied options. **Jev Fabric** connects callers to Jev and other decision providers. It is distinct from **Pi Fabric**.

**GDP Wired** is the tool the Rust Reflex implementation uses to check decision rules. For example, an uncertain routing choice must not send a request.

**Bend** is a programming language in which a developer can implement an algorithm and write proofs about its behavior. It is an option for Connectoid, not a required dependency.

**Dogfooding** means using Connectoid for our own Pi workflows to find failures and decide which safeguards to add.

**Operational metrics** are local measurements of how Connectoid performs, such as handoff duration or retry count. They describe outcomes without recording credentials or session content.

## What runs where

**Pi environment** means the Pi runtime, extensions, configuration, and model access available on a machine. It can start a new session without having a copy of any other machine's sessions.

**Machine** means a physical computer or virtual machine that can run work. A phone controlling a desktop is a client in that interaction, not the machine running Pi.

**Agent** is a running Pi worker that can use tools or wait for input. _Avoid_: using agent to mean a saved conversation.

**Session** is a Pi conversation and its recorded context, including the working directory. A session can outlive the agent that ran it.

**Terminal** is the live place where a user interacts with an agent. Closing a terminal and deleting a session are different actions.

**Herdr Core** manages the terminals Reflex uses. Its command-line client is `hc`. A kept terminal can recover on its host without moving the workspace to another machine.

**Workspace** means the project files an agent works on, including uncommitted edits. A saved session alone cannot reconstruct the workspace.

**Path mapping** links a project to its approved workspace folder on one machine. The same project can have a different folder on another machine.

**Task** is a unit of work, such as running a build. A task can run on another machine while the session stays on the desktop.

**Workspace isolation** keeps incoming work in a separate folder so the handoff cannot overwrite edits in the destination workspace.

**Reconciliation** compares the two versions and proposes how to combine them. Preparing a proposal and applying it are separate actions.

## Choosing a destination

**Session routing** decides which conversation should receive a request. Reflex can select a live terminal, a folder for a new session, or an earlier session to resume.

**Task placement** decides which eligible machine should run a task. Choosing a VM for a build does not move the session or authorize spending.

## Continuing work

**Remote control** lets a client interact with an agent that stays on its original machine. The client needs a working network path to that machine.

**Resume** means reopening a saved session. The process can be new even though the conversation continues.

**Handoff** is a planned move of a session and its required workspace state to another machine while the source is reachable. The destination resumes the same conversation.

**Checkpoint** is a saved recovery point for a session and its workspace. A checkpoint stored only on the source machine cannot protect against losing that machine.

**Recovery** restores work from an available checkpoint after a failure. Resuming a conversation does not prove that an interrupted command finished.

**Failover** switches responsibility to another machine when the original becomes unavailable. _Avoid_: assuming failover makes it safe to repeat a command.
