---
rfc: "YYYY-MM-DD-kebab-title"
title: "Short descriptive title"
status: draft
implementation: not-started
authors:
  - handle
created: YYYY-MM-DD
updated: YYYY-MM-DD
issue: null
milestone: null
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Short descriptive title

Copy this file to `YYYY-MM-DD-kebab-title.md`, fill in the tracking issue URL and other metadata,
and add the draft to the [index](README.md). Replace the prompts with answers; leave the milestone
`null` unless one has been assigned.

## Summary and motivation

State the decision, the problem it solves, the evidence that the problem exists, and what is
outside the decision. Why is an issue alone not enough?

## Observable behaviour

Show an example from a user's point of view: commands, output, files, refusals, exit status.
Distinguish before from after.

## Proof obligations

For a kernel decision: name the Lean definitions and theorems (written and proved first), the Rust
function that mirrors them, the vectors and mutants that tie the two, and what remains tested, not
proved. If no proved behaviour changes, say why.

## Design and boundaries

Name the owning crates, tiers and layers (kernel, core, edge), the direction of dependencies,
admitted data, and who can cause effects. For a protocol, specify ordering and recovery. For a
persisted shape or wire frame, say how it is versioned.

## Compatibility and reversibility

What does an existing config, pack, scripted invocation or JSON consumer observe? Explain the cost
of undoing this decision.

## Alternatives

Compare the strongest alternative, including leaving the behaviour unchanged. What evidence would
change the choice?

## Evidence and rollout

List the proof, fixture, real-binary test or other check that would establish each claim. Describe
independently safe implementation steps and the observable finish line. Link the issues for split
work; do not guess a release date.

## Unresolved questions

List the questions that must be answered before acceptance. Identify the owner decision needed and
reflect blockers in `blocked_on`.

## Decision log

Record dated owner decisions, rationale and material amendments. On implementation, note any
differences from the accepted design and update the frontmatter and index. A merged draft is not
owner acceptance.
