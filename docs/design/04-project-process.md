# 04 · Project process

> **Updated 2026-12-04.** Owner decision D7 adopts this process; D6 replaces hosted CI with local
> Buildbot. Changes: no `.github/workflows` and no required hosted checks (the required status is
> the local Buildbot qualification, as in gripsack); `CODEOWNERS`, `PULL_REQUEST_TEMPLATE.md` and
> `scripts/labels.sh` exist from the first commit; RFC acceptance is owner-only (Q7 closed);
> `scripts/rfc_frontmatter.py` is part of `scripts/gate`.

The new project reuses the process gripsack runs today, with the small differences its sibling
projects (writfold, tauten) already made and three additions that a data-heavy, contributor-facing
project needs. Where the three siblings differ, this document picks one and says why.

## 1. Where the process is defined today (sources)

| Topic | gripsack | writfold / tauten |
|---|---|---|
| Decisions, triage labels, scheduling, closure | `gripsack/GOVERNANCE.md` (26 lines) | `writfold/GOVERNANCE.md`, `tauten/GOVERNANCE.md` ("Who does what", "Where decisions live") |
| Intake and commit rules | `gripsack/CONTRIBUTING.md`; `.github/ISSUE_TEMPLATE/{config.yml,bug_report.yml,feature_request.yml}` | same two issue forms in both |
| RFC process and registry | `gripsack/docs/rfcs/README.md`, `docs/rfcs/0000-template.md` | `writfold/docs/rfcs/README.md` + `scripts/rfc_frontmatter.py` (checked in its quality gate); `tauten/docs/rfcs/` |
| Specs and decision log | `gripsack` 1.0: `docs/spec/README.md`, `docs/spec/decisions.md` | — |
| PR shape | `.agents/skills/gripsack-pr/SKILL.md` (there is **no** `PULL_REQUEST_TEMPLATE` file and no `CODEOWNERS` in any of the three) | — |
| Release | `.agents/skills/gripsack-release/SKILL.md`, `scripts/release.py`, `.ci/pilot.json`; local Buildbot posts the required status `local-practical-qualification` (**the model deburr follows**) | writfold: `scripts/release`; tauten: `.github/workflows/{ci,proofs,release}.yml`, crates.io trusted publishing (not followed) |
| Agent rules | `gripsack/AGENTS.md` | `writfold/AGENTS.md` + generated `AGENTS.tauten.md`; `tauten/AGENTS.md` |
| Security | `gripsack/SECURITY.md` | — |
| Labels and milestones | On GitHub only; no labels file in tree | same |
| Grooming | Practised, not written down: milestone descriptions with "Start here, in order" and "Exit:", branch `docs/groom-062`, writfold's grooming reviews (`docs/rfcs/2026-11-25-agent-vocabulary/grooming.md`) | — |

Two facts to keep in view: labels, milestones and grooming are **conventions, not files**, so
this project has to write them down once; and gripsack is the strictest of the three on RFC
acceptance.

## 2. Governance (copied from gripsack, wording adapted)

- **The owner decides** scope, accepts or declines work, sets milestones and decides what ships.
  **Only the owner accepts or rejects an RFC.** Merging a draft, putting an issue in a milestone
  or passing the gate does not accept a design. (gripsack's rule. writfold moved to
  accept-by-default on 21 November 2026; open question Q7. The stricter rule is the default here
  because pack format, wire contract and registry trust are costly to reverse.)
- **Agents** may file issues, draft RFCs, implement accepted work, run the gates, open PRs, and
  close the issues their merged commits resolve. Planning agents write draft RFCs, not loose plan
  files (tauten's rule). An agent never accepts its own RFC.
- **Contributors** open issues. A PR needs an `accepted` issue behind it, with two exceptions:
  trivial fixes ("if you cannot tell whether it is trivial, it is not", writfold), and **pack
  data PRs** under the standing rule in §7.
- **Where decisions live** (tauten's table): direction in `AGENTS.md`; a design in an RFC; how a
  component is built in its spec; small choices in `docs/spec/decisions.md`; work in issues in
  milestones; user-visible change in `CHANGELOG.md`; what is proved in `proofs/claims.json` and
  `proofs/TRUST.md`.

## 3. Issues

Intake is GitHub issues only. Blank issues are disabled.

`.github/ISSUE_TEMPLATE/`:

| File | Labels applied | Required fields | Notes |
|---|---|---|---|
| `config.yml` | — | — | `blank_issues_enabled: false`; contact links: private vulnerability report (`SECURITY.md`), "RFC process and index" (`docs/rfcs/README.md`) |
| `bug_report.yml` | `bug`, `needs-triage` | What happened; what you expected; how to reproduce; `deburr --version` (prints engine version and embedded pack digests) | Same as gripsack's, with its "Suspected vulnerability? Stop here" banner |
| `false_positive.yml` (**new**) | `bug`, `false-positive`, `needs-triage` | The config snippet; the diagnostic as printed; tool and tool version; why it is valid (link to docs or source) | The most important report this project can get. Closed only with a fixture |
| `pack_request.yml` (**new**) | `pack`, `enhancement`, `needs-triage` | Tool; config file paths and format; link to the authoritative config reference; does the tool publish a schema; what the tool does with an unknown key | Replaces the old "49 planned tools" issue pile with a form that collects what the author skill needs |
| `feature_request.yml` | `enhancement`, `needs-triage` | What are you trying to do; what outcome | Optional: "Which contracts might change?", alternatives (gripsack's fields) |

Commits and PRs: `Refs #N` for partial work, `Closes #N` only in the change that lands the agreed
outcome on `main`. "Don't close an implementation issue just because its RFC was merged"
(gripsack). "Never close one to make a count" (writfold). PR titles use `feat:`, `fix:`, `chore:`,
`pack:`; branches `<feat|fix|chore|pack>/<slug>`; bot branches `packs/<tool>`.

PR body: gripsack's five headings (`what / why / how / evidence / checklist`), this time **as a
file** (`.github/PULL_REQUEST_TEMPLATE.md`), because outside contributors do not load agent
skills. Checklist: gates run and their actual results, or "not run" stated; changed behaviour
exercised through the real binary with before/after output; rule table, docs, CHANGELOG, RFC
`implementation` field and registry row updated; for a pack: every table has a `src`, fixtures
added, laws pass. Distinguish observed results from checks not run; do not commit logs as
evidence.

## 4. Labels

Created once by a script kept in the tree (`scripts/labels.sh`, a list of `gh label create`
calls), so the taxonomy is reviewable. This is a deliberate improvement: the siblings keep labels
only on GitHub.

| Group | Labels | Rule |
|---|---|---|
| Type (exactly one) | `bug`, `enhancement`, `documentation` | gripsack |
| Triage | `needs-triage`, `accepted`, `declined`, `blocked`, `needs-owner` | gripsack `GOVERNANCE.md`, unchanged. `needs-triage` is removed on acceptance or decline; `declined` closes as "not planned" with the reason; `blocked` links the dependency; `needs-owner` states the one question |
| Design | `needs-rfc`, `rfc`, `needs-proof` | `needs-rfc` is replaced by `rfc` when the RFC file is linked both ways. `needs-proof` is removed when the Lean obligation is discharged, not when a test passes |
| Priority | `priority:high`, `priority/first` | `priority/first` = first work packet in its milestone (gripsack) |
| Size | `size/S`, `size/M`, `size/L` | writfold |
| Area | `area/kernel` (includes proofs), `area/syntax`, `area/model`, `area/engine`, `area/lsp`, `area/cli`, `area/host`, `area/release`, `area/docs` | One per crate, as gripsack does. "A blocker or area is not a triage decision" |
| Packs (**new**) | `pack` (any pack work), `pack-refresh` (opened or updated by the watcher), `false-positive`, `oracle-disagrees` | gripsack's single `linter` label, split by what triage needs to see |
| Community | `good first issue`, `help wanted` | Pack issues for TOML tools with a published schema are the natural `good first issue` |
| Bots | `dependencies`, `github_actions`, `rust` | dependabot |

## 5. Milestones and grooming

**Naming.** Release versions without a prefix (`0.1.0`, `0.2.0`, …) as in tauten, plus:

- `Later`: "Work without an assigned release. No due date." Re-triaged at each milestone close.
- `Packs`: a standing milestone for pack additions and refreshes, which ship on the pack train
  and not with an engine release. It exists so the rule below still holds.

**Rules** (gripsack `GOVERNANCE.md`, writfold, tauten):

- All remaining and future work is an issue in a milestone. An issue with no milestone has not
  been triaged.
- The owner assigns accepted work to a release milestone or to `Later`. Do not invent a release
  or a due date.
- When a release is tagged, unfinished issues move to the agreed milestone or `Later` with a note
  on each, and the milestone is closed.
- The earliest open version milestone is the next release.

**Milestone descriptions are the plan.** As in gripsack's current milestones, each description
holds: the goal in one sentence; the design it implements (RFC or spec link); "**Start here, in
order:**" with issue numbers; "**Exit:**" as an observable finish line; and what is deliberately
not in it. [03](03-implementation-plan.md) §3 is written in that shape so it can be pasted.

**Grooming, written down.** The siblings groom but have no document for it. This project's
`GOVERNANCE.md` gets a short section that codifies what they do:

1. **When.** At each milestone close, and before the owner accepts a large RFC.
2. **Milestone grooming** (the `docs/groom-062` pattern). Read every open issue in the next
   milestone and in `Later`. For each: still wanted? duplicates merged? split if it is more than
   one PR? `size/*` set? does it need an RFC or a proof (`needs-rfc`, `needs-proof`)? is anything
   it waits on linked (`blocked`)? Then rewrite the milestone description: order, exit, non-goals.
   Record decisions that need the owner as `needs-owner` with the one question each.
3. **Design grooming** (writfold's grooming review). A dated review file next to the RFC it
   reviews, with one row per claim or construct and a verdict: **agree**, **disagree** (with the
   fix), **generalize** (two constructs are one) or **tweak**. The RFC is then edited, and its
   decision log gains a "groomed" line. "Keep it a draft until groomed."
4. **Definition of ready.** `accepted`; in a milestone; sized; an accepted RFC if it carried
   `needs-rfc`; proof obligations named if it carries `needs-proof`.
5. **Definition of done.** The agreed outcome is on `main` and gated; docs, rule table,
   CHANGELOG and RFC state updated in the same change; for a pack, fixtures and laws pass.
6. **Pack grooming** (new, monthly, mostly mechanical). From the watcher's state: packs whose
   verified range has not advanced for N upstream releases are listed; for each, refresh, lower
   its tier, or mark it unmaintained on the status page. No pack is deleted without a `declined`
   decision.

## 6. RFCs, specs and decisions

Copied from gripsack (`docs/rfcs/README.md`, `0000-template.md`), with writfold's checker.

- **Location and naming.** `docs/rfcs/YYYY-MM-DD-kebab-title.md`; the date is when drafting
  started. No serial numbers. A retitle keeps the filename. Heading `# RFC: Title`.
- **Frontmatter** (authoritative for RFC state; GitHub is authoritative for issue state):
  `rfc`, `title`, `status` (`draft | accepted | rejected | superseded`), `implementation`
  (`not-started | in-progress | partial | complete | removed | n/a`), `authors`, `created`,
  `updated`, `issue`, `milestone`, `supersedes`, `superseded_by`, `blocked_on`.
- **Template sections.** Summary and motivation · Observable behaviour · **Proof obligations** ·
  Design and boundaries · Compatibility and reversibility · Alternatives · Evidence and rollout ·
  Unresolved questions · Decision log. "Design and boundaries" names the owning crates, tiers and
  layers and who can cause effects, in Tauten terms.
- **Lifecycle.** Issue labelled `needs-rfc` → copy the template, link issue and RFC both ways,
  label `rfc`, add a registry row → review and grooming → the owner decides → implementation PRs
  use `Refs`/`Closes` and update `implementation` and the registry row → a later incompatible
  decision is a new RFC that supersedes. Rejected and superseded RFCs stay, linked both ways.
- **When an RFC is required here.** CLI verbs, flags, exit statuses or output shapes; the
  `diagnostics` and `request` frames; pack format, compiled-pack codec, index format, cache
  layout; registry trust (keys, signing, admission); new kernel decision logic; a new format
  parser and its projection; a new dependency, platform or release policy that is costly to
  undo; any exception to `AGENTS.md`. Not for bug fixes, pack data or upkeep.
- **Checker.** `scripts/rfc_frontmatter.py` (from writfold) runs in the gate: valid frontmatter,
  registry row present, links reciprocal.
- **Specs** (`docs/spec/`, gripsack 1.0's shape): one per component, under 200 lines, sections
  Purpose · Code · Interface · State and transitions · Claims · Errors · Design; edited in the
  same PR as the code. Claims have stable IDs and one kind (`lean`, `type`, `test`, `assume`) and
  are cited in code with `claim: ID`. `docs/spec/decisions.md` is append-only (`D-0001`, …).

## 7. Three additions for a data-heavy project

1. **Standing acceptance for pack data.** A PR that only changes `packs/<tool>/` for an existing
   pack, cites a source for every changed table, adds or updates fixtures and passes the gate
   does not need a pre-accepted issue. New packs need an accepted `pack_request` issue (the owner
   decides which tools are first-party). This keeps the "DefinitelyTyped model" from
   `griplint-py`'s README without flooding triage.
2. **Bot PRs are proposals.** The watcher opens PRs on `packs/<tool>` branches. A PR that only
   extends a verified range may be merged by an agent once gate and oracle pass; a PR that changes
   tables always gets a human or agent review against the upstream diff. Nothing auto-merges a
   table change. One open refresh issue per pack, reused, never one per upstream release
   (the fix gripsack already had to make).
3. **`CODEOWNERS`** exists from the start (owner owns everything). **Per-pack ownership** when outside maintainers appear: `packs/<tool>/` may name a
   maintainer, so that ownership of a tool's definitions can move to the people who change the
   tool (griplint-py's stated north star). Not created until there is a second maintainer.

## 8. Agent files and skills

| File | Content |
|---|---|
| `AGENTS.md` (+ `CLAUDE.md` symlink) | Mission and non-goals; Docker-first commands (`docker compose run --rm gate|proofs|mutants`); hard rules: rustls only; `check` never touches the network; never guess a key; a false positive is closed with a fixture; no `unwrap`; kernel first for decision logic, proofs before wiring; never weaken a law, fixture or baseline to pass; survival rule for artifacts; issues and milestones rule; docs updated with the change; site copy describes only exercised capabilities |
| `AGENTS.tauten.md` | Generated by `cargo tauten init`; not edited; `AGENTS.md` wins on conflict |
| `.agents/skills/pack-author/SKILL.md` | The `griplint-author` skill rewritten: research order (schema, source, docs), cite per table, free-form sections, version annotations, minimum fixture set, the three ways a linter teaches users to turn it off |
| `.agents/skills/pr/SKILL.md` | gripsack-pr's evidence contract (mirrors the PR template) |
| `.agents/skills/release/SKILL.md` | The release steps of [03](03-implementation-plan.md) §6 |
| `.agents/skills/groom/SKILL.md` | §5 above as a checklist (the siblings have no grooming skill; this is where it stops being tribal) |

## 9. Concrete file list for the repository (as built)

```
.github/
  ISSUE_TEMPLATE/config.yml
  ISSUE_TEMPLATE/bug_report.yml
  ISSUE_TEMPLATE/false_positive.yml
  ISSUE_TEMPLATE/pack_request.yml
  ISSUE_TEMPLATE/feature_request.yml
  PULL_REQUEST_TEMPLATE.md
  CODEOWNERS
  labels.yml                         # the label taxonomy (applied by scripts/labels.sh)
AGENTS.md  CLAUDE.md -> AGENTS.md  AGENTS.tauten.md
GOVERNANCE.md  CONTRIBUTING.md  SECURITY.md  CHANGELOG.md  LICENSE
docs/design/                         # this seed design, updated (00..05; decisions in docs/spec/decisions.md)
docs/rfcs/README.md  docs/rfcs/0000-template.md  docs/rfcs/YYYY-MM-DD-*.md
docs/spec/kernel.md                  # claims, Lean theorems, Rust functions
docs/RELEASING.md
scripts/gate  scripts/proofs  scripts/kernel_mutants.py  scripts/rfc_frontmatter.py
scripts/labels.sh  scripts/release  scripts/local_ci.py  scripts/setup_github.sh
.ci/pilot.json  compose.yaml  docker/Dockerfile        # Buildbot gates
tauten-baseline.json  proofs/  (lean-toolchain, lakefile.toml, Deburr/, Vectors.lean, vectors/)
.agents/skills/                      # pack-author, pr, release, groom (M1)
```

Repository settings (owner): `main` protected with the required status `local-practical-qualification`
(posted by the local Buildbot, as in gripsack) once the owner enables it; no DCO or CLA; no
workflows; no signing environment.

## 10. Website

A separate repository `deburr-dev/deburr-dev.github.io` (another agent creates it; not part of this repository), as for the siblings. Follow **writfold's** model
(plain committed HTML and CSS, no third-party requests, size budgets and link checks in
`scripts/check_site.py`, built locally and uploaded by hand to Pages, per `SHARED-BUILDBOT-CI-PLAN.md` decision 17), not gripsack's
custom generator, with two generated pages:

- **Tools**: one row per pack from the snapshot index: verified range, evidence tier, last
  moved. This page is the public face of the freshness design.
- **Rules**: generated from `rules.toml`, as tauten's `docs/RULES.md` is generated by
  `cargo tauten explain --markdown`.

Copy rules from writfold: describe only exercised capabilities as running; mark planned material
as planned; output shown as real is real.
