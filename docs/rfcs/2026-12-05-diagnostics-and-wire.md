---
rfc: "2026-12-05-diagnostics-and-wire"
title: "Diagnostics and the wire contract"
status: accepted
implementation: complete
authors:
  - codex
created: 2026-12-05
updated: 2026-12-05
issue: https://github.com/deburr-dev/deburr/issues/12
milestone: "0.1.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Diagnostics and the wire contract

## Summary and motivation

A host needs to distinguish a clean check from a failed checker, underline the same bytes as the CLI, and know **which definitions and tool version** produced the answer. It should not parse terminal output or link Rust crates to do that. This proposes the human shape, `deburr.request/v1` on stdin and `deburr.diagnostics/v1` on stdout for [#12](https://github.com/deburr-dev/deburr/issues/12), following [architecture §§4–9](../design/02-architecture.md). The TOML parser supplies spans and syntax errors today ([D-0008](../spec/decisions.md#d-0008-2026-12-05-the-toml-tree-and-its-span-laws-13)); it does **not** supply this public protocol. Examples below are proposed behaviour, not release output.

## Observable behaviour

Suppose `home/.config/helix/config.toml` consists of the following UTF-8 text with LF line endings and a final LF:

```toml
# π
[editor]
scrollof = 5
```

For illustration, take an engine `0.1.0`, pack `helix` r14 with the example digest below, and a caller-supplied verified version. Given `deburr check --request - --format json` and this stdin document:

```json
{"schema":"deburr.request/v1","layout":{"home":"home"},"paths":["home"],"tool_versions":{"helix":"25.07"},"probe":false}
```

the host receives **one** JSON object and status **1**. Here and in the human example the digest is illustrative, not a claim about a shipped pack.

```json
{
  "schema": "deburr.diagnostics/v1",
  "engine": "0.1.0",
  "packs": [{"id":"helix","revision":14,"sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","source":"embedded"}],
  "files": [{"path":"home/.config/helix/config.toml","tool":"helix","pack_revision":14,"tool_version":"25.07","version_source":"caller","standing":"verified"}],
  "diagnostics": [{
    "code":"DBR-K001","rule":"unknown-key","severity":"error","message":"unknown key `scrollof` in [editor]",
    "file":"home/.config/helix/config.toml","start":14,"end":22,"line":3,"column":1,"end_line":3,"end_column":9,
    "labels":[],"notes":["helix 25.07 (caller)"],"help":"did you mean `scrolloff`?",
    "fix":{"applicability":"maybe-incorrect","edits":[{"start":14,"end":22,"text":"scrolloff"}]},"standing":"verified"
  }],
  "skipped": 0,
  "summary": {"errors":1,"warnings":0,"infos":0,"files_checked":1}
}
```

Omit `--format json` for the human report on stderr (stdout empty):

```text
error[DBR-K001]: unknown key `scrollof` in [editor]
 --> home/.config/helix/config.toml:3:1
  |
3 | scrollof = 5
  | ^^^^^^^^
  = note: helix 25.07 (caller)
  = help: did you mean `scrolloff`?

1 file checked; 1 error, 0 warnings, 0 infos; 0 skipped
helix 25.07 (caller, verified); pack helix r14 sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef (embedded)
```

The heading is `severity[CODE]: message`, followed by the location and underlined source if located, secondary labels, zero or more `= note:` lines and at most one `= help:`. The footer gives counts and the selected pack and version provenance, including on a clean check. Gutter spacing, wrapping and prose are not machine interfaces. Colour only on a terminal stderr with `NO_COLOR` unset; JSON never contains terminal colour codes. Escape untrusted control characters in terminal text.

## Proof obligations

No new kernel decision. [Kernel spec](../spec/kernel.md) and [proof boundary](../../proofs/README.md) apply:

| Decision used here | Lean first; tested Rust mirror |
|---|---|
| Locate both bounds in the original bytes | `Position.scan_bounds`, `scan_mono`, `span_inside`, `scan_line_unit` (POS); `Span` (SPAN); `LineIndex::locate`, `Span` |
| Version, standing and severity | `Version.standing_*`, `Verdict.{verdict_never_raises,outside_at_most_warning,verdict_assumed,verdict_syntax,resolve_*,mem_unused}` (VER, VRD, SEV); `standing`, `verdict`, `resolve`, `unused` |
| Order and exit | `Order.{sort_perm_invariant,sort_perm,sort_sorted}`, `Exit.{exit_zero_iff,exit_two_iff,outside_range_never_fails}` (ORD, EXIT); `sort_keys`, `exit_status` |

`proofs/vectors/kernel.txt` ties the Lean definitions to `lean_vectors` replay and `scripts/kernel_mutants.py` calibration. This proves properties of the definitions, **not** Rust, Unicode rendering, redaction, field presence, stable file IDs or command-line plumbing. Those need fixtures and binary tests. Proposing a code for parser output does not require changing `Verdict.Kind`.

## Design and boundaries

`deburr-syntax` returns data; `deburr-model` owns `Code`, `Diagnostic`, `Report`, the rule table and the serializable data contract. `deburr-engine` matches files and packs, uses kernel decisions and returns a redacted report; `deburr-cli` decodes the request, renders the report and returns the kernel status. The edge (`deburr`, `deburr-host`) supplies streams, paths, pack bytes and permitted probe effects. The request is data, not authority to fetch a schema, approve a pack, execute a command line or write fixes. `check` remains offline and read-only (L5).

### Request and recovery

- `--request -` reads one UTF-8 JSON object to EOF (trailing whitespace OK, no second object). `schema` must be the exact string `deburr.request/v1`. `paths` is a required nonempty array of nonempty path strings, files or directories. Relative paths and layout roots resolve against the invocation's working directory, **not** against one another (`home` above does not become `home/home`). No glob or shell evaluation.
- Optional `layout`: omitted means `live`; `{"home":"DIR"}` maps `DIR` as the home root, with nonempty string `DIR`. Other layout modes need explicit support; refuse an unsupported request rather than silently checking a different tree. Optional `tool_versions` is an object from tool id to version string, default `{}`. It occupies the caller slot in caller > project > permitted probe > unknown. The numeric-dotted kernel parser decides whether a supplied string denotes a version; an unparseable version is unknown, not an error just because it is unverified.
- Optional `probe` is a boolean: `false` forbids probing; `true` permits it only where normal policy does. Omission uses that policy ([D-0005](../spec/decisions.md)): interactive on, `CI=true`, `--no-probe` and `--locked` off. No request can override those prohibitions or supply an executable. A resolved caller version does not need a probe.
- Do not combine the request with positional paths, `--layout` or `--tool-version`; fail usage rather than merge two caller inputs silently. Output format, fail threshold and restrictive flags remain CLI controls. Reject unknown request members, duplicate object keys, wrong types, unsupported schemas and malformed input before checking (status 2, reason on stderr, no success frame). No line-delimited recovery or implicit fallback to checking the working directory.

### Diagnostics frame

On completion (0 or 1), stdout in JSON mode contains exactly one UTF-8 object, followed by LF; no preamble, snippets, ANSI styling or progress. All members shown in the example are required, subject to the nullability below. Object member order is not semantic. Counts are nonnegative JSON integers; spans and pack revisions are unsigned 32-bit integers.

| Member | Meaning |
|---|---|
| `schema`, `engine` | Exact schema discriminator and reporting binary's version string. |
| `packs[]` | One record per selected pack used: `id`, integer `revision`, `sha256` (64 lowercase hex digits over canonical **compiled** bytes, [#11](https://github.com/deburr-dev/deburr/issues/11)), `source` (`embedded` or `local`). No path substituted for identity; this is not a digest over local TOML source. Admission is separate ([trust RFC](2026-12-04-local-packs-and-trust.md)). |
| `files[]` | Each checked file once: `path`, `tool` (selected pack id), `pack_revision` matching its `packs` record, `tool_version` (resolved string or `null` if unknown), `version_source` (`caller`, `config`, `probe` or `unknown`), `standing`. Do not advertise the newest verified version as a detected one. Use the same path string in every reference; reject a path that cannot be represented losslessly as UTF-8 rather than alias it. |
| `standing` | `verified` in range, `unverified-version` for either older or newer, `assumed-version` for unknown, on the file and each of its diagnostics. Derived from kernel standing; no separate wire verdict. |
| `diagnostics[]` | One entry per reported finding after severity resolution. Stable `code` (`DBR-` + family letter + three digits) and `rule` (rule-table slug), final `severity` (`error`, `warning`, `info`), plain-text `message`, `file` naming a `files` entry, primary location, `labels`, `notes`, `help`, `fix`, `standing`. A code is never recycled; consume `code`, not message text. |
| `skipped`, `summary` | `skipped` counts distinct unmatched files, not findings; they have no `files` entry or effect on status (L1). `summary.files_checked` equals `files.length`; `errors`, `warnings`, `infos` count the emitted findings of each severity, independent of threshold. Empty arrays and zero counts are explicit. |

- Primary `start`, `end` denote `[start,end)` **bytes** in the exact file checked, including any CRs, not a normalized buffer. A span may be empty, including at EOF. Use the smallest node at issue (L8). `line`, `column`, `end_line`, `end_column` locate the same two endpoints: **one-based lines and Unicode scalar columns**, LF starts the next line. A tab is one scalar; a four-byte emoji is one scalar, not two UTF-16 units. On UTF-8 text endpoints are scalar boundaries. An unlocated file-level finding has all six location members `null`; never invent `1:1`. For input without a UTF-8 text view, report the encoding error without a text location rather than count replacement characters. Refuse files too long for `u32` byte bounds as an incomplete check.
- `labels` is an array of `{start,end,message}` over the same file's bytes. `notes` is an array of strings; `help` is one string or `null`. `fix` is `null` or `{applicability,edits}` with `applicability` = `safe` or `maybe-incorrect`. Each edit `{start,end,text}` replaces original-file bytes by UTF-8 `text`; nonempty list, ascending offsets, disjoint ranges with no shared start. Apply as a group against the unchanged source, from the end if editing in place. A suggestion is not permission for `check` to write.
- Emit `packs` by id and `files` by path, lexicographic UTF-8 bytes; assign file IDs in that order. Order findings by the kernel key `(file ID, start, end, numeric code, redacted message bytes)`. For ordering only, an absent primary maps to `(0,0)`; this does not create a wire span. Give codes numeric ranks in printed-code order (family then three digits). Rules must produce a deterministic payload for a given key; combine related labels and notes in fixed source/rule order, not worker arrival order. The kernel sorts keys; it does not deduplicate reports (D-0003). Same engine, inputs, selected digests, resolved versions, flags and rendering mode give byte-identical output (L4); no timestamps or elapsed times.

### Severity, exit and privacy

For table-dependent unknown key/section, wrong type and bad value, older/newer caps the pack severity at warning; `assumed` uses the pack base. Syntax never weakens. Facts such as `removed` and `needs-newer` are not uncertain table coverage. Report the standing itself as information, never as an error. A real unknown key may still be an error on an assumed version. Severity selection for non-syntax findings is CLI override > inline directive > project override > version-adjusted pack default; `off` omits the finding. Syntax cannot be changed or suppressed. Unused suppressions are reported per SEV-3. This contract does not implement directive parsing or new CLI override flags.

| Run outcome | `--fail-on error` (default) | `--fail-on warning` |
|---|---:|---:|
| Completed; empty, suppressed only or info only | 0 | 0 |
| Completed; warning(s), no error | 0 | 1 |
| Completed; any error (including a TOML parse error) | 1 | 1 |
| Could not complete, whatever else was found | 2 | 2 |

`--fail-on` selects the threshold, **not** a filter or a severity override. Only `warning` and `error` are valid. Usage errors, unreadable requested input, refused/untrusted packs and internal failures are not a clean or partially successful check. On these paths do not emit a completed report; explain on stderr (internal error: `DBR-I001`; use pack-source spans where available). Hosts require both a complete valid frame **and** status 0/1; discard partial bytes on failure, including a crash or broken stream. There is no recovery by interpreting empty stdout as zero findings.

L7 is a producer obligation, not a terminal filter. Before constructing public diagnostics, keep pack-marked `secret` values (including nested or multiline values) out of **all** messages, parser error text, labels, notes, help, edit text, logs and failure stderr. Suppress a fix if it cannot be described without the value. Redact the **whole line** for every snippet or context line touching such a value; preserve original offsets, never offsets in the replacement text. If parse recovery cannot establish which text is safe, omit the excerpt and use a fixed syntax message instead of forwarding a parser's quotation. JSON contains no raw source excerpt. A consumer that displays its own snippets cannot infer secret markings from byte offsets: do not print file text without equivalent redaction information.

### Codes and TOML duplicates

The rule table is the authority for `code`, slug and `deburr explain`, not parser message wording. Preserve the families `S` syntax, `K` keys, `T` types/values, `D` per-key versions, `X` semantics, `P` packs/version notices and `I` internal. The first engine slice is S001, K001, K002, T001, T002 and D001 ([#16](https://github.com/deburr-dev/deburr/issues/16)); naming a family does not ship every rule in the architecture.

**TOML duplicates are `DBR-S001`**, with the parser's span; do not promise two entries, classify parser prose, or add a duplicate-detection pre-pass. `[a]` followed by two `x = …` assignments is a recoverable parse finding, not an internal error or an unmatched file. Reserve `DBR-S002` for a format/projection that both forbids duplicates and can establish them structurally. A format that legally repeats keys must not diagnose them merely for repeating ([#55](https://github.com/deburr-dev/deburr/issues/55)).

## Compatibility and reversibility

`--format json` selects v1; accept the explicit `--format json=v1` spelling. Readers ignore unknown **response members** but validate required members, types and discriminator. New rule codes are data, not new severity or standing enum values. Additive optional output fields need not fork v1; removing or reinterpreting fields, changing units, enum domains or nullability requires `deburr.diagnostics/v2` selected with `--format json=v2`. Serve both for one major version. Requests are independently discriminated: do not send new options to an older strict reader without knowing it supports them; incompatible request semantics require `deburr.request/v2`. Never silently reinterpret v1. Lock the versioned persisted shapes in Tauten (`[[workspace.metadata.tauten.persisted]]`, `tauten-persisted.lock`, TAU-R005) and publish `schema/diagnostics-v1.json` and `schema/request-v1.json` with implementation. A JSON consumer should not depend on indentation, key order, mutable prose or glyph width.

## Alternatives

- Human output or NDJSON events only: neither has an atomic completed report with selected inputs; a host could mistake truncation for success. A single frame plus process status needs no session protocol.
- UTF-16 columns or line/column-only edits: handy for an editor, wrong for slicing UTF-8 input. Compute protocol-specific positions at the boundary; keep byte spans authoritative.
- A duplicate pre-pass: one more TOML implementation must agree on dotted keys, quoted segments and table redefinitions. Revisit if a parser exposes structured duplicate errors and spans, or if evidence shows users need a distinct actionable TOML fix.

## Evidence and rollout

After owner acceptance, [#14](https://github.com/deburr-dev/deburr/issues/14) supplies canonical identity and pack errors, #16 the report, [#17](https://github.com/deburr-dev/deburr/issues/17) the renderers, stdin decoder, schema fixtures, persisted locks and binary checks. [#20](https://github.com/deburr-dev/deburr/issues/20) exercises per-pack laws. Later resolution, layouts/directives and local trust consume the same fields ([#25](https://github.com/deburr-dev/deburr/issues/25), [#31](https://github.com/deburr-dev/deburr/issues/31), [#33](https://github.com/deburr-dev/deburr/issues/33)); do not advertise an unsupported mode or fabricate a probe or selected pack.

Acceptance evidence for implementation: feed the request above to the binary and slice its reported/edit ranges; check exact no-colour human and JSON fixtures per implemented code. Cover multibyte prefixes on the same line, CRLF, EOF and absent spans; shuffle discovery and compare report bytes; check skipped-only, warning-only at both thresholds, syntax despite suppression, and unreadable input alongside findings. Validate clean and non-clean frames against the schema; reject malformed, trailing and unsupported requests without checking anything. Inject a sentinel secret in a valid multiline value, an adjacent snippet and malformed syntax; assert it occurs nowhere in either stream or fix. Check that a TOML duplicate produces `DBR-S001`. These are delivery criteria, not evidence claimed by this document.

## Unresolved questions

None blocking implementation.

## Decision log

- 2026-12-05: drafted for #12 after the TOML span work; no implementation or owner decision.
- 2026-12-05: [groomed](2026-12-05-diagnostics-and-wire-grooming.md); clarified failure framing, version standing, redaction during parser recovery and the #55 choice. Still a draft.
- 2026-12-05: **accepted by the owner**, including `DBR-S001` for TOML duplicates and no second scanner. The request decoder and renderers are not yet implemented ([#17](https://github.com/deburr-dev/deburr/issues/17)).
- 2026-12-05: `check` implements the request decoder, human and v1 JSON reports and
  exit thresholds. The [request](../../schema/request-v1.json) and
  [report](../../schema/diagnostics-v1.json) schemas ship with binary tests and
  [persisted type locks](../../tauten-persisted.lock). Probe, local-pack, later layout and
  fix adapters are not implied by the presence of fields in a versioned frame.
