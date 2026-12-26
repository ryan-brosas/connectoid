---
trigger: model_decision
description: Load when continuing Connectoid design, product grilling, terminology/glossary updates, or Reflex behavior research.
---

# Connectoid planning and grilling rules

Read [docs/planning/README.md](../../docs/planning/README.md), [GLOSSARY.md](../../GLOSSARY.md), and [docs/planning/grilling.md](../../docs/planning/grilling.md) before continuing the design. Follow [Resume here](../../docs/planning/README.md#resume-here) for the next question. Keep the grilling log chronological even when questions are answered out of order. Consult [docs/planning/reflex-notes.md](../../docs/planning/reflex-notes.md) before assuming a feature needs a rewrite.

Use `grilling` for product choices, `trace-code` for claims about Reflex, and `domain-modeling` for terminology. Apply `technical-writing` and `unslop` to the debrief.

1. Ask one question at a time. State the assumption, give a counterexample, and recommend an answer. Say what observable result would show the recommendation was wrong. Distinguish owner priorities from release requirements.
2. Record the answer, reason, and remaining uncertainty in `docs/planning/grilling.md`. Keep question IDs stable. Preserve earlier decisions when recording a reversal. Never turn a recommendation into a user decision.
3. Update `docs/planning/README.md` resume links and any agreed scope that changed. Keep `README.md` as a directory, not a status log.
4. Record settled terms in `GLOSSARY.md`. Leave disputed definitions in the grilling log. Keep source evidence in `docs/planning/reflex-notes.md` with the revision inspected.
5. Verify links and heading anchors after moving a section.
