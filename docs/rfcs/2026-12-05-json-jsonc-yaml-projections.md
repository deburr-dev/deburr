---
rfc: "2026-12-05-json-jsonc-yaml-projections"
title: "JSON, JSONC and YAML projections"
status: draft
implementation: not-started
authors:
  - deburr contributors
created: 2026-12-05
updated: 2026-12-05
issue: https://github.com/deburr-dev/deburr/issues/29
milestone: "0.3.0"
supersedes: []
superseded_by: []
blocked_on:
  - "Owner decision on contextual scalar replay for YAML (4WA9)"
---

# RFC: JSON, JSONC and YAML projections

## Summary and motivation

Give the existing rule walk an ordered table, array or scalar view of first-party JSON and YAML settings, **without losing which bytes the user would edit**. JSONC is an explicit dialect, not a recovery mode. YAML needs two views: semantic values, and physical occurrences in the input. [S2, D-0012](../spec/decisions.md#d-0012-2026-12-05-yaml-events-locate-values-but-do-not-suffice-for-l8-s2-58) tested the latter question on a pinned corpus. All 3,397 valid-input event ranges were in bounds after coordinate conversion, yet a flow-map end event selected a comma instead of `}`. The parser is a candidate, not a selected production dependency. The spike was not a JSON parser comparison or a run of any config-consuming tool.

## Observable behaviour (proposed)

A pack selects the parser. In strict JSON `{"na\u006de": 3,}` has a trailing-comma syntax finding; in JSONC that comma is legal. Both spell the same key `name`. An unknown-key finding selects the original quoted key (escape included); a wrong-type finding selects `3`, not the key, comment or entire object. Comments are not allowed in strict JSON even if the same file would parse in JSONC. No silent retry with the more permissive dialect.

In YAML `count: &n three` followed by `limit: *n`, a type mismatch for `limit` selects `*n`. If useful, label `three` where the value was written. A wrong key *inside* an aliased mapping selects the physical key token, with the use site as context. Do not offer an edit at an alias that actually changes the definition or edits a different use. These are acceptance examples, not shipped outputs.

## Proof obligations

No new kernel decision is proposed. Use `Span::{contains,hull,disjoint}` and `LineIndex::locate` as they stand. [POS-1..6 and SPAN-1..3](../spec/kernel.md) are about Lean positions and interval algebra; vectors test the Rust mirror. They do **not** establish which bytes constitute a YAML scalar, how JSON escapes decode, parser recovery, alias binding, or L8. L8 holds for diagnostics only when every primary range selects the smallest relevant occurrence in its original file. Cover that with independently annotated bytes and end-to-end findings. Keep `parse(source[span]) == value` visible as a separate syntax acceptance criterion; see the open decision below. Any proposed change to a kernel decision would need Lean first, regenerated vectors and calibrated Rust mirrors before implementation.

## Design and boundaries

**One projection contract.** `deburr-syntax` (core) takes an explicit format and UTF-8 text, with no I/O. Paths select packs at the edge/engine, not dialects inside the parser. `json`, `jsonc` and `yaml` become admissible pack format names only when implemented; never use these relaxed readers for the request or pack contract. Keep source order, decoded keys, typed values and both half-open UTF-8 byte bounds. Objects/mappings project to tables and sequences to arrays; a scalar document stays a scalar. A pack's root schema is checked against the actual kind. No fabricated root table. The file extent includes all bytes; a diagnostic on the root value uses its token/collection extent, not surrounding comments. `Entry.whole` covers key through value, with separators/interior whitespace inside the hull and exterior trivia excluded. A string's lexical range includes quotes. Expose a shared rule-walk view, not a second rule engine for YAML. No TOML change.

**JSON and JSONC.** Scan original bytes and build nodes while consuming tokens; never remove comments, deserialize to a map or reserialize for offsets. Strict grammar is [RFC 8259](https://www.rfc-editor.org/rfc/rfc8259); JSONC adds `//` and non-nesting `/* … */` comments as whitespace and one optional trailing comma after a nonempty final element/member. Comment markers in strings are data. No JSON5 unquoted keys, single quotes, hex numbers, NaN or Infinity. Decode surrogate pairs; an unpaired escape cannot stand for a Rust Unicode scalar. Keep integer vs fractional/exponent number spelling and apply the documented numeric representation only after checking it; never turn overflow into a saturated integer, infinity or a misleading valid value. An unrepresentable legal value is a projection limitation, not an invented syntax error. Keep object members in order, including duplicate decoded names: RFC 8259 recommends uniqueness but does not forbid repetitions. Do not silently choose a winner or issue `DBR-S002` merely because a name recurs.

**YAML.** Parse YAML 1.2 events, not a constructed map that has already lost the keys. Resolve scalars using the [1.2.2 core schema](https://yaml.org/spec/1.2.2/#103-core-schema), respecting quoting and core tags; `"true"` and plain `true` are different kinds. Test actual target-tool loader semantics before admitting a pack: do not assume YAML 1.1 booleans, implicit time values, merge-key expansion or execution of application tags. For a string-keyed configuration mapping retain decoded key identity **and** its authored token; structurally forbidden equal keys get `DBR-S002` at the second key, with the first available as a label. Do not stringify a sequence key, merge documents into one map, discard tags that alter a value, or call those legal YAML constructs malformed. Retain document boundaries. A valid input that the selected tool accepts but the common view cannot represent is a qualification blocker for that profile. If encountered at runtime, explicitly report that checking could not complete, not an empty success or a syntax finding. Same for unrepresentable legal JSON values. An unrelated parser limitation is not a claim about a tool.

Build an original-byte token/source map alongside events. Match actual delimiters at the right nesting depth, including empty collections, implicit flow pairs and structure created by indentation. Distinguish a syntactically absent value's zero-width insertion point from the comma, colon or following key. Capture block headers, body and owned trailing line breaks without capturing a sibling's indentation. Capture properties (`&name`, tags) separately from the lexical value. Never infer the end of a scalar from its decoded length. Convert character offsets into UTF-8 byte boundaries on the unmodified source (e.g. a monotone index with EOF); derive display/LSP positions from those bytes. The candidate's scanner is private: use a supported token interface, or implement a source-token pass and demonstrate it agrees on the pinned corpus. Do not depend on private internals or search forward for a matching character that may occur in quotes or comments.

Bind each `*name` to the most recent preceding definition in its document, including rebinding. Store reference edges and source occurrences, not eagerly cloned subtrees with definition spans pasted under each use. Keep physical containment separate from reference edges; reference traversal never claims that the definition is lexically inside the alias. Traverse with an explicit depth/work bound, cycle detection and reuse of completed `(definition, schema)` evaluations; retain per-use provenance. Recursive aliases, resource exhaustion or an unrepresentable graph must not overflow, loop or yield a clean partial check. No cross-document bindings or edits through shared references. Redact both defining and referring sites if a path is secret; if the safe extent is unknown, omit snippets and parser quotations per the [wire RFC](2026-12-05-diagnostics-and-wire.md).

**Recovery and effects.** Return a partial tree and syntax diagnostics over known physical text; anchor malformed tokens on their lexeme and a missing token at its insertion point (EOF may be empty). Respect the JSON/YAML grammar when resynchronizing; do not lint invented members after a parse failure. Well-formed siblings may still be available for editing. The host retains encoding and file-read responsibilities. Syntax errors use the existing syntax family and kernel severity/exit decisions. Inputs outside supported projection capability are incomplete runs under the wire contract, not `DBR-S001`. No network, includes, schema fetches, writes, constructors or new wire fields.

## Compatibility and reversibility

Public byte ranges and pack dialect names are costly to change, but an internal tokenizer can be replaced if fixtures still select the same input. TOML, CLI flags, diagnostics v1 and the kernel remain unchanged. This proposal does not select a JSON library, admit a production YAML crate, or deliver a pack. gitconfig/ssh, RON and argument-file readers are outside the [rescoped issue](https://github.com/deburr-dev/deburr/issues/29#issuecomment-7421148956).

## Alternatives

- Event-only YAML plus a byte map: simplest; refuted by `4ABK`, `4WA9` and `X38W` even on ASCII. Token evidence is required, not just a coordinate conversion.
- A lossless YAML concrete-syntax reader instead of events plus a second pass: prefer it if it meets the same corpus, binding, invalid-input and dependency requirements with less duplicated grammar. S2 did not evaluate such a reader. Keep YAML unshipped rather than underline an approximate parent node.
- Strip comments then use a JSON value deserializer: offsets shift and duplicate keys may disappear. Native byte tokens serve both JSON dialects; another public parser remains possible if it preserves the same occurrences.

## Evidence and rollout

After owner acceptance, qualify strict JSON and JSONC independently of YAML. Use paired documents differing only in dialect; fixtures for escaped duplicate spellings, CRLF, astral escapes, comments adjacent to values, trailing commas, malformed Unicode, numeric limits and truncated objects. Compare supported values to an independent reference parser, and diagnostic byte slices to hand-annotated source (not values printed by the parser under test).

For YAML, first recover exact ranges on D-0012's named cases and preserve the full suite's valid/invalid classifications. Add nested explicit indent, empty/null distinctions, trailing-comma flow maps, comments, tags, repeated and recursive anchors, alias-to-container and malformed-prefix fixtures. Check byte bounds and character boundaries on broken as well as complete input; check nesting/disjointness of physical occurrences, scalar replay and reference value agreement. Add bounded parser fuzz targets (including depth/expansion limits); exercise primary/secondary spans, L7 and L8 through the same engine walk used for TOML. Use first-party settings and actual consumer behaviour for projection qualification ([YAML packs #30](https://github.com/deburr-dev/deburr/issues/30), [JSON #50](https://github.com/deburr-dev/deburr/issues/50) and [#51](https://github.com/deburr-dev/deburr/issues/51)). None of those delivery checks was run by S2. Do not mark #29 done on the strength of this RFC or the spike.

## Unresolved question

**Owner: should context-dependent YAML scalars be checked by replay in their original indentation/directive context in addition to exact lexical-byte checks, rather than by the unconditional standalone-slice law?** `4WA9`'s exact `|2\n    xxx\n` decodes to `"xxx\n"` in place and `"  xxx\n"` alone. Changing the tokenizer cannot change this grammar rule. Implicit empty values likewise have no standalone spelling. Recommend an explicit architecture amendment distinguishing standalone and context-dependent replay, with regression tests for both. This draft does **not** amend that law, redefine a span as normalized text, or relax L8. Until the owner decides, the unconditional law remains in force and YAML qualification is blocked.

## Decision log

- 2026-12-05: Drafted for #29 after [S2 (#58)](https://github.com/deburr-dev/deburr/issues/58); no parser dependency approved.
- 2026-12-05: [Groomed](2026-12-05-json-jsonc-yaml-projections-grooming.md): separated lexical selection from isolated semantic replay; kept the inconsistent YAML requirement visible for owner review. Draft, not accepted or implemented.
