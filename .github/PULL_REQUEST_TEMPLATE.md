## what
<!-- One paragraph: the change as a user of deburr would observe it. -->

## why
<!-- Motivation. `Refs #N` for partial work, `Closes #N` only if this finishes it. Link the governing RFC if one is required. -->

## how
<!-- Key implementation decisions; anything a reviewer would trip on. -->

## evidence
<!-- Output from the real binary, before/after, in a fenced block. State what you did NOT run. Do not paste logs as evidence. -->

## checklist
- [ ] `scripts/gate` run; actual results (or "not run" and why) stated above
- [ ] changed behaviour exercised through the real `deburr` binary, before/after shown
- [ ] kernel decision changed? Lean updated and proved first, vectors regenerated (`scripts/proofs --write`), Rust mirrors it
- [ ] rule table, docs, CHANGELOG, and the RFC `implementation` field + index row updated where affected
- [ ] pack change? every table has a `src`, fixtures added, laws pass, no key guessed
