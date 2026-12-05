---
rfc: "2026-12-05-local-schema-import"
title: "Local JSON Schema import into pack format 1"
status: draft
implementation: not-started
authors:
  - codex
created: 2026-12-05
updated: 2026-12-05
issue: https://github.com/deburr-dev/deburr/issues/27
milestone: "0.2.0"
supersedes: []
superseded_by: []
blocked_on:
  - "Owner decision: accept the author command, loss policy and reviewed overlay contract?"
---

# RFC: Local JSON Schema import into pack format 1

## Summary and motivation

**Proposed author tool, not a new validator in `check`.** Turn pinned local resources into an ordinary [format-1 pack](2026-12-05-pack-format-1.md) and a reviewable account of what it cannot check. The [S4 measurements, counterexamples and replay](../spec/decisions.md#d-0013-2026-12-05-import-the-shape-review-the-parser-differences-s4-27) cover Starship 1.27.0 and all four Yazi 26.9.1 user-config schemas. Starship's 121 schema root keys agree with the reviewed pack; the set of accepted **values** does not. Yazi's schema repo has a separate commit, 19 references to local companion resources, open tables and one invalid 2020-12 tuple. No jj/mise packs, Lua, schema registry, new pack vocabulary or implicit network access. `check --schema` (#38) is not this author workflow.

## Observable behaviour

Proposed invocation (not available today):

```sh
deburr pack import --recipe starship/import.toml --inputs vendor --out generated/starship
# On updating a tag, optionally compare two complete local inputs:
deburr pack import --recipe new/import.toml --previous old/import.toml --inputs vendor --out generated/change
```

One recipe per tool release; multiple config roots in a single pack. `--inputs` is a directory of **already acquired** bytes. No implicit cwd inputs, URL, git checkout, `$schema` fetch, subprocess, user config, environment-based probe, external patch code or pack approval. Produce exactly `pack.toml` and `import.json` in a *new* output directory. Status 0 means both were produced and the existing compiler accepted the pack; a lossy rule is neither an import error nor evidence of verification. A malformed argument, schema refusal, stale overlay, mismatched hash or I/O failure exits 2, with reason and location on stderr; never an apparently successful partial directory. Stage in a temporary sibling then rename without replacing any existing destination. No stdout on success. A reviewer or gate can independently refuse an unreviewed report diff. Running `check` does not run this command or write a cache.

## Proof obligations

No change to a kernel decision. Pack trust, order, version standing and severity still use the accepted definitions. The new obligations are **tested**, not Lean claims: every exact lowering agrees on the stated projection; every reported widening accepts at least the source language on that projection; ref failures never silently drop a branch; all committed reader-visible behavior survives regeneration. Source documents and actual tools can disagree. That requires a separate reviewed parser comparison, not a proof about JSON Schema.

## Design and boundaries

### Local inputs and identity

Version-1 recipe: UTF-8 TOML, reject duplicate/unknown keys. Example of the complete base job shape (a schema-only candidate; the actual Starship release recipe must include the overlay below):

```toml
recipe = 1
tag = "v1.27.0"
version = "1.27.0"
evidence = "reviewed"
[pack]
id = "starship"
revision = 1
engine_min = "0.1.0"
[tool]
upstream = "starship/starship"
versioning = "semver"
on-unknown = "warns"
probe = {bin = "starship", args = "--version"}
[source.schema]
kind = "schema"
repo = "starship/starship"
rev = "f8e4e2155542cc84f49b342122d371f74e0ad253"
[source.schema.blobs]
".github/config-schema.json" = "e50ce5f3e41e5c089b1074b174447650364797a4212d3e4ba8de628a8fae5ce2"
[file.config]
format = "toml"
match = ["{home}/.config/starship.toml"]
root = "schema:.github/config-schema.json"
```

- `tag` labels the tool release; `version` is its asserted numeric dotted version, not a version scraped from the schema. Single-release `coverage.verified = [version,version]`. Other manifest metadata is checked by the ordinary compiler. The recipe author supplies `evidence` and `on-unknown`; neither a clean log nor a deterministic printer establishes them. Do not publish unless the weakest-table badge is justified. Any reviewed overlay precludes `derived`; a reviewed exception alone is not an `oracle`.
- Source IDs and watch paths use the format-1 grammar. `repo` is an attribution (`owner/name`, not a URL to open); `rev` is the full lowercase 40-hex Git commit for this recipe version. Each blob key is an exact upstream-relative path; value is its raw lowercase SHA-256. Read exactly `INPUTS/<source-id>/<rev>/<watch-path>` from beneath the supplied directory, disallow symlink/path escapes and nonregular inputs, hash the buffer actually parsed. No opening files named by the document. All source/doc/schema citations, including overlay source citations, require listed blobs. Only schema-kind blobs are parsed as schemas; parser source is evidence, never executed. Emit format-1 `source.<id> = {kind,rev,watch}` and preserve the repo and hashes in the report. This matters for Yazi: `tool.upstream = "sxyazi/yazi"` is **not** `source.schema.repo = "yazi-rs/schemas"`.
- `file.<id>.root` is `source-id:watch-path`, naming a whole schema document. Each root must lower to a table; don't coerce a scalar/union/free root to an empty table. The file metadata, Linux config layout and any matching overrides require parser/source review, not inference from the name of a schema. Yazi's candidate files are `{config}/yazi/{yazi,keymap,theme,vfs}.toml` (four literal patterns in separate file records, not brace syntax in a pattern). Verify each against the pinned loader and default merge; do not match arbitrary files called `theme.toml`.
- `--previous` runs the *same* converter with the previous recipe and blobs. Refuse a different tool ID, non-increasing numeric version or equal/reused pack revision. It supplies a baseline, not authorization to claim a version interval. No discovery of the previous/next tag. Without the flag the report has `changes: []`.

### Resolver and input limits

`deburr-model` takes byte buffers and a manifest of local identifiers and returns data. Edge code reads the listed inputs and publishes outputs; no FS/network capability in the converter or kernel. Decode UTF-8 JSON strictly (no duplicates, trailing text, invalid escapes, nonfinite input or lossy f64 conversion of literals/bounds). Recipe v1 recognizes the declared `https://json-schema.org/draft/2020-12/schema` dialect; absent or different dialect, nested `$id`/anchors/dynamic scope or unknown required vocabulary: refuse with source and pointer. A document-root `$id` labels the resource; **never retrieve it**. Limit input to 64 resources, 8 MiB total schema bytes, 64 MiB total non-schema evidence, 128 nested input containers, 100,000 expanded schema occurrences per recipe; refuse before exceeding the limit and also respect the format-1 compiler's output depth limit. Bound output bytes to 32 MiB per file before publication. Refuse without truncation.

For `$ref`, allow an empty or `#/...` fragment on a listed local document. Parse fragment escapes per RFC 6901 (percent-decode UTF-8 once, then `~1`, `~0`; reject malformed escapes). A fragment-only ref stays in the current resource. An optional URI **path** resolves relative to its current resource's watch directory, or a single leading `/` denotes the same source's bundle root. Match a listed path, never an OS absolute path. Reject `.`/`..` segments, schemes/authorities including `file:`, queries, encoded separators in resource paths, backslashes, cross-source refs, missing targets, non-schema targets and cycles. No addressable anchors besides pointer fragments. Thus `/schemas/types/u16.json` resolves to the pinned `schemas/types/u16.json`; `https://.../u16.json` is refused even if reachable. Resolve from the target document on subsequent hops. Memoize by resource+pointer, detect cycles on the active chain, charge repeated expansion against the output budget. Report every ref occurrence and its target, including ref sites inside definitions or a tolerated tuple. `$defs` stores definitions, not fields. A `$ref` with constraint siblings means intersection in this dialect, not substitution with siblings discarded.

### Lowering: retain what can be justified

The exactness domain and physical counts are defined in D-0013. Never claim this subset recognizes all user values of the upstream binary. Compose only positive widenings: if retaining all sibling assertions is impossible, keep a known necessary constraint and report precisely which other assertions were lost. Do not invert an approximate predicate under `not` or use one to choose a branch. Cases for recipe v1:

| Source | Proposed format-1 rule and review consequence |
|---|---|
| `type` scalar or list | `boolean`→`bool`, `string`→`string`, `null`→`null`, `array`→`item`, `object`→table. Multiple types → inclusive union, enforcing applicable assertions on each arm. `number` → `any(int,float)`; `integer` → `any(int,float)` **with a loss** (an integral float is an integer under JSON Schema). Explicit integral bounds fitting i64 constrain the int arm only; report unenforced float integrality/bounds, never round or clamp. A cited TOML-parser overlay can restore integer-only acceptance. Treat TOML-only reads such as owned-string datetimes separately. |
| Literal `enum`/`const` | Exact homogeneous nonempty string or boolean enum (singleton for `const`). For integral i64 choices keep the int enum and widen with a float arm, reporting numeric equality loss. Partition mixed representable literals into typed alternatives; include a safe outer-kind alternative for each unrepresentable literal, report each widening, never just remove it. Empty/invalid source enum is a refusal. No default insertion, case folding or inferred date/version. |
| Object | Keep literal `properties`, quote decoded key segments. `additionalProperties:false` closes; `true` **or absent** opens; schema becomes `each`. Exact fields shadow `each`. Without an explicit object type, object keywords alone cannot imply that scalars are illegal: retain a justified enclosing type or widen/report, never invent it. `required` and presence dependencies have no format-1 equivalent. |
| `patternProperties` | Not literal keys. If there is exactly one pattern and `additionalProperties:false`, keep explicit properties and set `each` to the pattern value schema. This only widens: an unmatched literal originally had to pass its literal rule; a matching literal had to pass **both**; every originally accepted nonliteral name had to match the pattern. No regex execution or disjointness guess. Report unvalidated names and unvalidated pattern intersections at literal fields. This retains both VFS map levels and the root `$schema` literal. Otherwise keep literal rules and open the remainder; report every skipped pattern-value and remainder rule. When unmatched names are allowed, imposing the pattern value on all names could reject valid input. |
| Array | Homogeneous `items` applies to **every** member; absent/true → `[free]`. No cardinality, distinctness or positional checks: report `minItems`, `maxItems`, etc. `prefixItems` plus arbitrary trailing elements cannot be approximated by applying one tuple slot to the whole array; widen item to free, report skipped tuple/remaining-item rules. |
| `anyOf` / `oneOf` | Inclusive alternatives → `any`. Canonicalize and collapse identical arms (one survivor = that arm, `free` absorbs). Exclusive alternatives can become `any` exactly only when disjoint in the source, with no widening in the branches; a sufficient mechanical criterion is disjoint outer kinds (treat numeric kinds as overlapping). Otherwise use inclusive alternatives and report lost exclusivity/branch constraints. Preserve sibling assertions: for `fetchers/items` keep the object/fields and report the lost presence condition; never replace the whole object by `free` because a branch only contains `required`. |
| Conjunction and negation | For `$ref` siblings or `allOf`, intersect simple same-kind inclusive integer bounds on the int arm when expressible. If remaining conjunction cannot be represented, prefer the explicit sibling type with its properties/items/bounds, otherwise the first supported conjunct in document array order (`$ref` target first for a ref); account for every skipped conjunct. If a type is unsatisfiable, don't emit an impossible format-1 enum. Boolean true → `free`; false → `free` plus reported loss (no bottom). For `not`, conditionals and unfamiliar assertions, discard the **whole** affected assertion and report its pointer; never translate a negative or conditional assertion as unconditional. Keep independent positive siblings. A required unsupported dialect/vocabulary is fatal instead. |
| Other constraints and annotations | Report `pattern`, string length, nonintegral/out-of-range bounds, numeric format hints, etc., without inventing checks. `default`, `title`, `description`, `format` are annotations in this profile. No default values in output/report; record skipped annotation names and pointers. Copy a nonempty `description` to `doc` only at a legal field outside `any`; report copied vs omitted. `deprecated:true` lacks a start version: report, never fabricate a dated deprecation. |

**Invalid Yazi tuple:** do not claim that draft 2020-12 has array-valued `items`. Normally refuse malformed known keywords. The only proposed recovery is an explicit recipe `[[tolerate]]` with `at = "<source>:<path>#<pointer-to-items>"`, `kind = "legacy-items-array"` and `sha256 = "<digest of that document>"`. Require a nonempty array of schema objects at that exact site. Resolve and inventory every slot (including the fourth ref's sibling bounds); emit `[free]` for this array, retain independent enclosing assertions where expressible. Record the recovery and every bypassed slot assertion. A stale/unconsumed exception refuses. This is a named widening, **not** draft-07 validation. Without a toleration, Yazi's other roots can still be explored in a different explicit recipe; never pretend the four-root job succeeded.

### Review overlay and provenance

Emit source `src` at the root and on all structured tables, using `source-id:watch-path[#/pointer]` (root of a document has no fragment). Preserve origins across inlining: a referenced definition is cited at its **definition**, with the use site and resolved target associated in `import.json`. Preserve literal keys, open remainder, annotations, bounds and distinct branches. Never infer a secret flag, a version boundary or closure from the absence of a key in one schema. Yazi `vfs` permits provider-specific extra fields: don't enumerate credentials from a plugin as core fields, or emit source/default values in the loss report.

The optional ordered recipe `[[override]]` array patches the **expanded, cited** format-1 candidate, before final compilation. Use an RFC 6901 pointer `at` from the manifest root into a `file.<id>.root` schema (or field key position); arrays use zero-based decimal indices. Use the normalized format-1 constructor object form and canonical set order for locating branches. Each entry has `op`, `at`, `expect`, `src` and nonempty `reason`; `src` must resolve to a pinned watch path. Exactly these operations:

- `set`, with `value` = complete format-1 schema: replace a schema, or add one literal field. Require `expect` = SHA-256 of the target's format-1 canonical JSON subtree immediately before this operation. For a new field, use `expect = "absent:<parent-sha256>"` and require its literal name absent. Canonicalize again after each operation. No arbitrary JSON Patch, file deletion or metadata rewrite. Set the new outer schema's citation to the reviewed `src`; any structured descendants introduced by the reviewer need their own source. Record the old source(s) as well as the new source; changing a prior schema table must not erase the upstream lineage.
- `or`, with `value` = one additional format-1 schema: wrap the old schema, with its citations intact, and the new branch in an `any` cited to the override. Move any field annotations to the outer field rather than into a branch. Check the same old digest. Example: `at = "/file/config/root/key/character"`, `value = "[free]"`, `src = "module:src/configs/character.rs#CharacterConfig"`. Keep the original table cited to the schema. The final format-1 compiler rejects duplicates, invalid field annotations or an invalid root. A missing target, stale precondition, unused entry or invalid citation is fatal, never silently skipped.

Apply the operations in recipe order; no substring or dotted-path matching. Multiple instances of one referenced definition can have different parser semantics; don't widen all tables globally. The actual Starship overlay must account for *all* the positional sites, aliases, datetime cases, env-var name collisions, numerical checks and source data in D-0013, not only its `character` example. Generate nothing into the checked-in pack until its complete existing fixtures and source review agree. D-0013 describes evidence for Starship, not overrides to apply automatically to Yazi.

### Outputs and regeneration

- Produce a normal TOML manifest, not a new loader format. Normalize with the format-1 compiler rules including set order and version spelling. Proposed deterministic author printer: emit scalar/array members before child tables, each group sorted by decoded UTF-8 key bytes. Print a child table as a fully qualified `["path"."to"."key"]` (including empty tables); array elements may use inline tables with sorted keys. Quote all key segments and strings as TOML basic strings, escaping quote/backslash and U+0000–001F/U+007F as needed (`\u00xx` lowercase for controls). Minimal decimal integers, lowercase booleans, ` = ` assignments, comma-space separators, exactly one blank line between table blocks, UTF-8 LF with final LF. No input-path/timestamp comments. Recompile rendered bytes, require the same canonical digest. Raw generated TOML hash, upstream blob hash and compiled pack identity are three different preimages.
- `import.json`: object with `v:1`, `tool` (pack id), `tag`, `version`, `inputs`, `pack_file_sha256`, `compiled_sha256`, `events`, `changes`. Inputs: `source`, `repo`, `rev`, `path`, `sha256`, sorted by source/path. Events: `source`, `path`, `pointer`, `out` (format-1 schema pointer, null for inventory-only sites), `kind` (`ref`, `annotation`, `widen`, `tolerate`, `override`), `rule` (keyword or override op), `action` (short converter-defined token, e.g. `array-item-free`, `keep-int-bound`, `omit-required`), `related` (sorted array of cited source locations, including ref target or old/new override sources). Keep separate entries for affected output sites; an unknown keyword's opaque payload is not itself a schema tree. For bypassed **known** sub-schemas, inventory skipped descendant keywords/refs too, even if not reachable from the final pack. Source pointers suffice to inspect constraints; don't copy example/default/user values. Never emit machine paths, wall clock, hash-map order, fresh random IDs or secrets. Reuse canonical JSON encoding/key order as in format 1 (no trailing LF); sort event and change records by their encoded bytes, omit exact duplicates. Import report is not the diagnostics/v1 wire or part of pack selection.
- `changes` with a previous recipe: compare the final per-file literal-key paths (RFC 6901, include enclosing `each`/`item` and canonical `any` branches); records `{file,at,kind,before,after}`, kind `added`, `removed`, `changed`; absent side null, other side SHA-256 of its normalized value-rule subtree **without citations, docs or lifecycle metadata**. Compare only existing/applicable sides; report a changed subtree and every changed literal descendant, not a fabricated rename. Before comparing `any`, order stripped arms by their stripped bytes, so provenance-only edits do not reorder the shape diff. Recipe/report still carry the full sources/digests, and the complete generated pack diff still matters. Schema appearances/disappearances produce **candidates** for `since`/`removed`, not automatic historical facts. Affirm with a cited parser review across consecutive actual releases; add confirmed boundaries in the reviewed pack recipe, preserving previously supported names as dated entries if needed. A mode that silently ends support at an inferred boundary is not this proposal.

## Compatibility and alternatives

No change to `check`, discovery, trust, diagnostics, format-1 semantics or existing packs on acceptance of the RFC alone. `import.json` and recipe v1 would be new, durable interfaces; reject unknown versions. Leaving Starship hand-reviewed avoids generation but makes upstream drift harder to audit. Treating schema as the parser would regress known-good TOML. Extending format 1 with regular expressions, cardinality, presence and tuple validation would improve fidelity but needs its own performance, compatibility and diagnostic design. Fetching `$ref` or using an external validator in `check` violates offline scope. A generator that stalls on all unsupported assertions is safer than guessing but cannot maintain either measured pack; explicit widenings plus a reviewed loss diff are the proposed compromise. An unresolvable dependency, by contrast, is never a recoverable widening.

## Evidence and rollout

1. After owner acceptance, implement the pure converter and local author command. Exercise typed/enumerated unions (including integral floats), ref use/definition citations, explicit vs default openness, same-name literal vs pattern, branch overlap, loss at every required/length/bound site and every tolerated tuple slot. Test missing/wrong blob, duplicate keys, symlink escape, URL, cyclic/oversize input, stale override and all-or-nothing failure; no network in the test sandbox. Test that overriding one site cannot accidentally alter a different use of the same ref.
2. Check in reproducible first-party recipes and redistributable pinned local inputs (including licenses), or provision a hash-verified read-only fixture bundle before the offline gate. The gate itself must need no download and cannot skip absent inputs. Re-run from two unrelated temporary paths with different directory iteration order; require byte-identical `pack.toml` **and** `import.json`, compare to reviewed outputs, check compiled identity. Randomized or “equivalent JSON” output is not sufficient. Raw input hashes and provenance should change when a source changes even if value shapes do not.
3. Exercise a real **next tag** in the same gate: Starship v1.26.0 → v1.27.0, raw paths/commits/hashes and changed keys in D-0013. Generate each release twice, rerun `--previous`, compare both output pairs byte-for-byte. Require the four new JJ module root names, and nested additions in GitBranch/Sudo/Vcs. Verify unchanged rules survive, stale overlay refuses, and a source-only revision changes provenance without a spurious lifetime. Never label a not-yet-released tag as tested. On the next actual update, stage new pinned bytes externally, update the recipe and its revision, compare with the last released recipe, review every changed loss/override/citation, rerun the real-tool fixtures, then decide the verified interval. No auto-approval or maturity promotion.
4. Re-derive Starship **without losing reviewed behavior**: compare all old accepted/diagnosed cases including branch-level diagnostics and spans, key aliases, `env_var.format`, dates vs borrowed strings and positional `character`; exercise with the pinned binary. For Yazi, test each of the four user files against its real default-merge/parser behavior, including partial input, typo, type, invalid color, VFS name and keymap item. Show at least one intentionally accepted unsupported value per loss family. Pin accepted secrets handling before describing provider-specific fields. Only then change embedded pack data, rule-facing docs and changelog. #27 remains open until delivery, not closed by the spike.

## Unresolved questions

Owner: accept this local recipe/command, conservative widening with explicit invalid-tuple tolerance, and guarded reviewed overlay? If the answer is no, retain the existing reviewed pack and measured spike; don't expose a speculative library/CLI or advertise Yazi support. This RFC proposes no owner decision about publication.

## Decision log

- 2026-12-05: drafted for [#27](https://github.com/deburr-dev/deburr/issues/27), following measured S4 (D-0013). No production importer implemented.
- 2026-12-05: [groomed](2026-12-05-local-schema-import-grooming.md); separated schema shape from parser fidelity, admitted only explicit local bundle refs and specified the real next-tag control. Remains draft pending owner review.
