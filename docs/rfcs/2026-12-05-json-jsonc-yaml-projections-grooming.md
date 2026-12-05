# Design review: JSON, JSONC and YAML projections (2026-12-05)

Review of the [draft for #29](2026-12-05-json-jsonc-yaml-projections.md), informed by the [S2 experiment](../spec/decisions.md#d-0012-2026-12-05-yaml-events-locate-values-but-do-not-suffice-for-l8-s2-58). Verdicts are design review, not parser qualification.

| Claim reviewed | Verdict | Disposition |
|---|---|---|
| One typed view can serve the pack walk. | Agree | Preserve ordered occurrences, actual root kind and physical token spans; do not coerce values or fork the rule engine. |
| JSONC can be the default fallback for broken JSON. | Disagree | Dispatch by pack; comments and a final comma are JSONC additions only. Keep the strict wire/pack readers separate. |
| Decoded JSON object/string/number values identify their source. | Disagree | Compare decoded keys but select their quoted spelling. Keep repetitions and numeric tokens; do not silently round an overflowing integer or call a valid unrepresentable input clean. |
| Repeated keys are always a syntax error. | Tweak | Distinguish JSON's recommendation from YAML mapping uniqueness. Reserve `DBR-S002` for a forbidden, structurally established duplicate. No TOML change. |
| YAML events alone supply the exact spans once converted to bytes. | Disagree | `4ABK` selects a comma for `MappingEnd`; `X38W` includes an anchor in the scalar event. Require independent original-byte token evidence. No dependency decision. |
| An exact block span guarantees the same value on standalone reparse. | Disagree | `4WA9` changes meaning even after trimming exactly the next key's indentation. Do not change the law by changing the test: block YAML qualification on an explicit owner decision. |
| An alias can just be a copy of its target. | Disagree | `3GZX` rebinds the same spelling; keep document-local references and distinguish the use token, target key/value and secondary labels. No edits through shared aliases. Bound graph traversal; never silently skip cycles. |
| Every legal YAML node fits a string-keyed config table. | Disagree | Preserve document and tag semantics, test against the tool, and treat unrepresentable accepted input as a qualification blocker. Do not stringify a complex key or invent a parser error. |
| UTF-8 mapping, display positions and parser recovery are the same obligation. | Generalize | Map original occurrences before calling `LineIndex`. Invalid input needs token/insertion-point fixtures and safe partial trees. Never echo secret values at either end of an alias. |
| Passing the suite establishes L8 and release readiness. | Disagree | The suite classifies inputs, not the target of each diagnostic. Require exact authored-byte fixtures, differential value tests, bounded fuzzing and pack-level checks. Kernel proofs concern interval/position operations only. |

**Disposition:** retain `draft`, `not-started`. The owner has not accepted contextual replay, selected a YAML backend or approved a new dependency.
