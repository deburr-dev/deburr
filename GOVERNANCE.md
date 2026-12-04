# Governance

The owner decides deburr's scope, accepts or declines work, sets release milestones, and decides what ships. Contributors and agents may report problems, draft RFCs, review proposals, and implement accepted work. **Only the owner can accept or reject an RFC.** Merging a draft, putting an issue in a milestone, or passing the gate does not accept a design. (Pack data has a standing acceptance, below.)

## Who does what

- **The owner** decides scope, accepts or declines work, accepts or rejects RFCs, assigns milestones, decides what ships and tags releases.
- **Agents** may file issues, draft RFCs, implement accepted work, run the gate, open PRs, and close the issues their merged commits resolve. Planning agents write draft RFCs, not loose plan files. An agent never accepts its own RFC.
- **Contributors** open issues. A PR needs an `accepted` issue behind it, with two exceptions: a trivial fix (if you cannot tell whether it is trivial, it is not) and a pack data PR under the standing rule below.

## Triage

A [GitHub issue](https://github.com/deburr-dev/deburr/issues) tracks a problem, the agreed outcome, and the work left to do. Open one before substantial work; for exceptions and private security reporting, see [Contributing](CONTRIBUTING.md). The full label set is in [.github/labels.yml](.github/labels.yml) (applied by `scripts/labels.sh`).

| Label | How to use it |
| --- | --- |
| `needs-triage` | New issue awaiting an owner decision. Remove on acceptance or decline. |
| `accepted` | The owner wants this outcome. If it needs an RFC, implementation still waits for the owner to accept the design. |
| `declined` | The owner decided not to pursue the issue. Record why and close as not planned, not completed. |
| `blocked` | Work cannot proceed. Link the dependency or state what would unblock it. |
| `needs-owner` | State the one question only the owner can settle. Remove when the answer is recorded. |
| `needs-rfc` | A design decision is required before implementation. |
| `rfc` | The issue tracks a specific RFC; link the file from the issue and the issue from the RFC. Replaces `needs-rfc` when the RFC is linked. |
| `needs-proof` | A kernel decision needs its Lean obligation discharged (and, later, proved over the extracted Rust). Remove when the theorem is proved, not when a test passes. |

Use exactly one type label (`bug`, `enhancement` or `documentation`). Add an area when it helps route work: `area/kernel` (includes proofs), `area/syntax`, `area/model`, `area/engine`, `area/lsp`, `area/cli`, `area/host`, `area/release`, `area/docs`; a size (`size/S`, `size/M`, `size/L`); and for packs `pack`, `pack-refresh`, `false-positive`, `oracle-disagrees`. A blocker or area is not a triage decision. `priority/first` marks the first work packet in its milestone.

## Milestones and scheduling

The owner assigns accepted work to a [release milestone](https://github.com/deburr-dev/deburr/milestones) (`0.1.0`, `0.2.0`, ...), to `Packs` (pack additions and refreshes), or to `Later`. An issue with no milestone has not been triaged. Do not invent a release or due date. The earliest open version milestone is the next release. When a release is tagged, move unfinished issues to the agreed milestone or `Later`, note why on each, and close the milestone.

Milestone descriptions are the plan: the goal in one sentence, the design it implements, "Start here, in order" with issue numbers, "Exit" as an observable finish line, and what is deliberately not in it.

## Grooming

1. **When.** At each milestone close, and before the owner accepts a large RFC.
2. **Milestone grooming.** Read every open issue in the next milestone and in `Later`. For each: still wanted? duplicates merged? split if it is more than one PR? `size/*` set? does it need an RFC or a proof (`needs-rfc`, `needs-proof`)? is what it waits on linked (`blocked`)? Then rewrite the milestone description. Record decisions that need the owner as `needs-owner` with the one question each.
3. **Design grooming.** A dated review file next to the RFC it reviews, one row per claim or construct with a verdict: **agree**, **disagree** (with the fix), **generalize** or **tweak**. The RFC is then edited and its decision log gains a "groomed" line. Keep an RFC a draft until groomed.
4. **Definition of ready.** `accepted`; in a milestone; sized; an accepted RFC if it carried `needs-rfc`; proof obligations named if it carries `needs-proof`.
5. **Definition of done.** The agreed outcome is on `main` and gated; docs, rule table, CHANGELOG and RFC state updated in the same change; for a pack, fixtures and laws pass.
6. **Pack grooming** (monthly, mostly mechanical). Packs whose verified range has not advanced for N upstream releases are listed; for each, refresh, lower its tier, or mark it unmaintained on the status page. No pack is deleted without a `declined` decision.

## Closure

Use `Refs #N` for partial work and `Closes #N` only when the agreed outcome lands on `main`. RFC acceptance is a decision, not evidence of delivery. Never close an issue to make a count. Keep design decisions, implementation state and supersession links in the [RFC index](docs/rfcs/README.md); keep release-facing changes in [CHANGELOG.md](CHANGELOG.md).

## Standing acceptance for pack data

A PR that only changes `packs/<tool>/` for an existing pack, cites a source for every changed table, adds or updates fixtures and passes the gate does not need a pre-accepted issue. A **new** pack needs an accepted `pack_request` issue (the owner decides which tools are first-party). Bot PRs from the upstream watcher are proposals: one that only extends a verified range may be merged once the gate passes; one that changes tables always gets review against the upstream diff. Nothing auto-merges a table change.

## Where decisions live

Direction in [AGENTS.md](AGENTS.md); a design in an RFC; how a component is built in its spec (`docs/spec/`); small choices in [docs/spec/decisions.md](docs/spec/decisions.md); work in issues in milestones; user-visible change in [CHANGELOG.md](CHANGELOG.md); what is proved in `proofs/` and [docs/spec/kernel.md](docs/spec/kernel.md).
