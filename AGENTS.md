# Connectoid

Connectoid is an independent Rust rewrite of Reflex for Pi on Linux, starting with Omarchy. Preserve the maintained Linux Reflex fork's behavior by default. Check its source and tests before asking for a new decision. Ask only when the reference leaves a real choice or conflicts with the agreed Pi scope. Pi Fabric is part of the Pi environment that Connectoid manages. Do not redesign Fabric as part of this rewrite. This project is in design. Planning does not authorize implementation.

Read the [planning brief](docs/planning/README.md), [glossary](GLOSSARY.md), and [grilling log](docs/planning/grilling.md) before continuing the design. Follow [Resume here](docs/planning/README.md#resume-here) for the next question. The log stays chronological, even when the user takes questions out of order. Consult the [Reflex notes](docs/planning/reflex-notes.md) before assuming a feature needs a rewrite.

For independent Connectoid investigations, use Pi Fabric workers over Herdr Core. Give each scout a bounded question, task-only context, and a short answer limit. Use `agents.spawn` with `readOnly: true` for a one-off source check. Keep decisions and verification in the main session. Do not send the same assignment to a second worker.

## Keep the planning record current

Use the available skills for the question at hand. Use `grilling` for product choices, `trace-code` for claims about Reflex, and `domain-modeling` for terminology. Apply `technical-writing` and `unslop` to the debrief.

1. Ask one question at a time. State the assumption, give a counterexample, and recommend an answer. Say what observable result would show the recommendation was wrong. Distinguish the owner's priorities from release requirements.
2. Record the answer, reason, and remaining uncertainty in the log. Keep question IDs stable. Preserve earlier decisions when recording a reversal. Never turn a recommendation into a user decision.
3. Update the brief's resume links and any agreed scope that changed. Keep the project README as a directory, not another status log.
4. Record terms the owner settles in the glossary. Leave disputed definitions in the log. Keep source evidence in the Reflex notes, with the revision inspected.
5. Verify links and heading anchors after moving a section.
