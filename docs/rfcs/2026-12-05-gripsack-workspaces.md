---
rfc: "2026-12-05-gripsack-workspaces"
title: "Checking Gripsack workspaces"
status: accepted
implementation: complete
authors:
  - codex
created: 2026-12-05
updated: 2026-12-05
issue: https://github.com/deburr-dev/deburr/issues/68
milestone: "0.1.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Checking Gripsack workspaces

## Decision: read-only plan input

Check the **workspace that would be deployed**, not the home on the machine running deburr. For [#68](https://github.com/deburr-dev/deburr/issues/68), consume one externally produced Gripsack 1.0 home plan per environment. The destination chooses the pack; the workspace source supplies the bytes and is the diagnostic path. The owner accepted no edit authority or lock-derived versions. Those remain [separate proposals](2026-12-05-gripsack-edits-and-versions.md).

The upstream reference is `gripsack-dev/gripsack` at **`8ff37fb41b1b61e1fa1f38b0746aff4f1a6e0d2a`**: [CLI and the plan v1 envelope][cli], [layers][machines]. Validate the frame, not the version string of a `grip` found on PATH.

In an isolated home with that revision (`grip 1.0.0`), `plan default --json --locked` and `plan work --json --locked` mapped `~/.config/helix/config.toml` to `home/.config/helix/config.toml` and `home.work/.config/helix/config.toml` respectively. The plans also contained a copy from `configs/history.toml`, a `.profile` block and a tool link. After `grip lock --check`, `grip run -- deburr --version` ran `deburr 0.0.1`: the path tool was named `checker`, exposed the command `deburr`, and recorded **no tool version**. This exercises the upstream inputs and command distinction, not the proposed deburr layout, a release asset or an apply.

## One invocation, one environment

In an isolated Gripsack **home workspace** (its root is the current directory in this example), with a qualified 1.0 producer and `plan_file` a caller-owned temporary file outside the workspace:

```sh
grip --home lock --check &&
  grip plan laptop --json --locked > "$plan_file" &&
  grip run -- deburr check --layout gripsack=laptop --gripsack-plan "$plan_file" --format json .
```

`lock --check` asks offline whether the lock answers the declarations. A nonzero producer status stops the caller; a failed producer's stdout is not a partial plan. `plan` is home-only: `-C` does **not** turn an arbitrary checkout into the home workspace. A CI fixture must configure its own isolated home workspace. Deburr neither discovers nor starts `grip`, completes a lock, probes executables, runs hooks, applies a generation, writes a cache, nor opens the network. Producing the file or preparing a pinned tool belongs outside `deburr check`.

- Exactly one positional workspace root; a relative plan filename is relative to the invocation directory, **not** that root. `--gripsack-plan -` reads one UTF-8 Gripsack JSON object to EOF. `--layout gripsack=ENV` requires an exact `plan.environment` match (`default` is a name). Bare `--layout gripsack` uses the supplied plan's environment, not a machine guess. A second environment needs a second invocation and report. The caller pairs the root with a plan it produced there: v1 has no workspace identifier, source digest or generation token.
- Never sniff stdin. `--request -` is already the strict [`deburr.request/v1`](2026-12-05-diagnostics-and-wire.md#request-and-recovery) decoder. Reject **any** combination of `--request` with these layout/plan inputs (including a plan from a file). Accept neither a naked plan as a request nor a `plan` member in request v1. Hosts can pass `--tool-version` explicitly with the layout CLI, not by sending two frames down one pipe. A future combined host request needs a separately selected contract.
- Require the `diagnostics` and `plan` members of the successful envelope, integer `plan.format = 1`, and the required v1 fields/types and consistent nullable row shapes in [the upstream table][cli]. Allow additive members; reject unsupported format, malformed/duplicate keys or destinations, contradictory or unsupported row semantics, producer errors, trailing data or missing plan. Do not replay upstream diagnostic text into a lint report. A refusal is status **2**, reason on stderr, no completed JSON frame; never fall back to walking `home/` or live files. Valid reports retain the [normal 0/1 threshold](2026-12-05-diagnostics-and-wire.md#severity-exit-and-privacy).

## Proof obligations before implementation

This layout projects external paths and bytes, not new standing, severity, ordering or exit rules. Keep [SPAN, POS, VER, VRD and EXIT](../spec/kernel.md); test the projection, not a claim that Lean proved the filesystem or Gripsack's producer.

## Turning rows into inputs (#68)

Do not reconstruct the overlay. In the upstream [machine fixture][machine-test], `home/.bashrc` supplies the default block; `home.laptop/.bashrc` replaces its content on `laptop`, which also inherits `home.work/`. In the same test, `[environments.work.files]` maps `~/.gitconfig` to `conf/gitconfig`. Given that winning row, match `~/.gitconfig` and locate findings at `conf/gitconfig`, **not** `.gitconfig` under a guessed `home.work/`. Expanded tree mappings are already individual destinations. Do not include a hidden base file, merge files from two environments, or read the live destination to fill a gap.

| Desired row in `plan.destinations[]` | Check |
|---|---|
| `kind=file` or `executable`, `tool=null`, `mode=link` or `copy` | Match the logical destination. If a supported file definition matches, read the regular workspace source once. The executable bit is not permission to execute a file; scripts with no matching definition stay unmatched. |
| `mode=block` | A source fragment, not the entire destination. Only a file definition and parser explicitly supporting that fragment **without surrounding content** may emit findings, with spans into the fragment. Pack format 1 has no such declaration. Skip blocks in the initial slice, with an explanation; no whole-file parse, merge, required-key rule or fix. |
| `kind=symlink` | Skip the link as a source; do not follow it to another workspace, store object or home file. This differs from a regular source deployed in **mode** `link`. |
| `kind=tool`, `tool` set | Tool-tree contents and exposed commands are not workspace config. Do not open `source` (which may even be the empty tree path); command rows can supply #70 evidence only. |
| `kind=null, source=null, tool=null` | Current-generation-only destination. No desired input. Do not reopen a removed/restored path. |

`action` describes a deployment preview, not a lint filter: check a desired supported source even when `action=nothing` or a destination has drift. Never act on `takes_over`, `pending`, `hooks` or `unprobed`. Match normalized `~/P` in the target home namespace (`~/.config/P` against `{config}/P` for the default XDG layout). A normalized absolute destination is **data**, not a filename to open: match only within an explicitly known target root; otherwise skip and explain. Never import the runner's HOME/XDG mapping for another machine, match by basename, or interpret shell/environment expansions. Source paths are nonempty normalized workspace-relative UTF-8 paths: reject absolute paths, NUL, empty/`.`/`..` components before opening anything.

The edge pins the explicitly supplied workspace directory (including a user-selected link to the workspace itself). Open selected sources beneath that directory, refusing symlink traversal, special nodes, crossings into Gripsack state and replacements that invalidate the observed source identity. Do not use `canonicalize` plus a later unguarded open. A missing/unreadable matched source or a planned regular file now replaced by a symlink means the check is incomplete (2), not a skip. Neither the destination nor a tool-tree path is an alternate source. Input confinement is not authenticity: a caller must trust the checkout and the producer it pairs with it.

`files[].path`, diagnostic `file`, labels and byte offsets refer to exactly the workspace source checked (relative to the invocation if reached by relative path); no resolved store name. Identical checks of one source are reported once. If two destinations would check one source under different file definitions or version contexts, refuse the ambiguous projection instead of issuing incompatible edits or two meanings for one v1 path. Keep v1 `skipped` a count of distinct unmatched files, not a count of deployment rows. Unsupported blocks and other excluded rows can be explained separately: a human skip note for a block; in JSON, an additive `layout_skips` list of `{destination,reason}` in destination order, not synthetic lint findings. Nothing skipped fails a run by itself. Initial Gripsack-mode reports have `fix:null`.

## Delivery and rejection tests

`deburr-cli` owns exclusivity, envelope decoding and streams; `deburr-engine` projects validated rows and resolves versions against admitted pack data; `deburr-host` supplies bounded read-only file/identity capabilities. No Gripsack crate, manifest evaluator or spawn port is added to `check`. Not changing Gripsack is intentional: [#61](https://github.com/deburr-dev/deburr/issues/61) separately qualifies `grip run -- deburr check …` as an ordinary pinned tool; pre-apply checks or native diagnostic ingestion would be Gripsack-owner decisions, not a side effect of this RFC.

| Gate | Consumer-visible result |
|---|---|
| #68, after the check/report CLI: capture a successful 1.0 plan in a disposable home. Use the upstream [plan JSON example][plan-test] and [machine example][machine-test]; add a small synthetic matched config with non-ASCII bytes before a typo in the winning layer and an explicit `[files]` mapping. Repeat for default and laptop. | Reports select by destination; slicing the **source** bytes yields the bad key. Hidden layers, tool trees, symlink leaves, unsupported blocks and current-only paths have no findings. A `nothing` row still gets linted. Source mapped incompatibly twice refuses. |
| Wrong format, unsupported enum, duplicate destination/key, wrong env, source traversal, swapped source symlink, inaccessible matched source, producer failure, stdin request/plan collision. Add a harmless future member. | Failures cannot produce a clean frame or trigger fallback. The additive member does not change findings. In a read-only/no-network sandbox with no `grip` executable the saved-plan check still works and changes neither workspace, home nor state. |

Walking `home/` is still useful for a plain mirror, but cannot implement these fixtures. Reimplementing Gripsack's layer rules or parsing its terminal text gives deburr a second, drifting planner. Automatically launching a binary from PATH would also confound offline checking with external discovery. A future upstream interface binding a workspace, generation, source identity and guarded edit could justify relaxing edit refusal; a richer stable environment/command contract could simplify the lock join. Neither is assumed here.

## Decision log

- 2026-12-05: proposed for #68, #69 and #70. No implementation or owner acceptance.
- 2026-12-05: [groomed](2026-12-05-gripsack-workspaces-grooming.md); separated plan input from request stdin, desired mappings from edit authority, and lock evidence from wire provenance. Owner decision requested on the read-only boundary and subsequent native lock interface.
- 2026-12-05: **owner accepted the read-only plan layout for 0.1.0 only**. Edit authority and native lock evidence remain draft; they are not prerequisites for checking a saved plan.

[cli]: https://github.com/gripsack-dev/gripsack/blob/8ff37fb41b1b61e1fa1f38b0746aff4f1a6e0d2a/docs/spec/cli.md
[machines]: https://github.com/gripsack-dev/gripsack/blob/8ff37fb41b1b61e1fa1f38b0746aff4f1a6e0d2a/docs/spec/machines.md
[plan-test]: https://github.com/gripsack-dev/gripsack/blob/8ff37fb41b1b61e1fa1f38b0746aff4f1a6e0d2a/e2e/test_plan_check.py
[machine-test]: https://github.com/gripsack-dev/gripsack/blob/8ff37fb41b1b61e1fa1f38b0746aff4f1a6e0d2a/e2e/test_machines.py
