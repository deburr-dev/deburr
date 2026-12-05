---
rfc: "2026-12-05-pack-format-1"
title: "Pack format 1"
status: accepted
implementation: complete
authors:
  - codex
created: 2026-12-05
updated: 2026-12-05
issue: https://github.com/deburr-dev/deburr/issues/11
milestone: "0.1.0"
supersedes: []
superseded_by: []
blocked_on: []
---

# RFC: Pack format 1

## Summary and motivation

Use TOML to author one cited, version-aware description of a tool. Compile it to one canonical JSON document; its SHA-256 identifies the rules that produced a finding. A local **source-file pin** still authenticates the exact file read. Neither digest attests that a key is correct.

The [seed form](../design/01-definitions-freshness.md#4-the-definition-model-compatibility-data-not-one-table-per-version) cannot be read literally: TOML cannot make `file` both an array of tables and a map indexed by file id. Use maps keyed by id throughout. This is a proposal for the compiler and its inputs, not a shipped pack, rule, probe or CLI. The owner decides which tools ship ([D-0006/7](../spec/decisions.md)); alacritty below is a size comparison only.

## Observable behaviour

A complete author file for a **fictional** tool (examples are not upstream coverage claims):

```toml
pack = 1
id = "demo"
revision = 1
engine_min = "0.1.0"

[tool]
upstream = "example:demo"
versioning = "numeric"
on-unknown = "warns"

[coverage]
verified = ["1.0", "v1"]
evidence = "reviewed"

[source.s]
kind = "docs"
rev = "v1"
watch = ["config.md"]

[file.config]
format = "toml"
match = ["{config}/demo.toml"]

[file.config.root]
src = "s:config.md"
key.rulers = "[int]"
```

Given this pack, `rulers = [80, "wide"]` in the matched file has a wrong-type finding on `"wide"`, not on the whole line. An unrelated `demo.toml` does not match merely by basename. Changing `key.rulers` to `"[intr]"` is an error *in the pack*, at that declaration: no recovered or partly compiled rules reach the walk. Removing just a comment does not change the selected pack's reported digest. The same edit to a pinned local TOML file does require a new file pin. Today the TOML tree exists ([D-0008](../spec/decisions.md)); these pack behaviours do not.

## Proof obligations

**None new.** The compiler supplies data, not a second definition of version order, severity, admission or selection. Use the [existing claims](../spec/kernel.md): VER for boundaries, VRD-1 for `free`, VRD-2/3 for weakening, ADM-1..5 for trust, SEL-1..4 for ranking. Those are Lean theorems; the Rust mirrors are tested against vectors. No theorem says two TOML spellings compile to identical bytes, that SHA-256 was correctly computed, or that no renderer leaks a value. Those require tests below. A change to a kernel decision would be separate, Lean first.

## Design and boundaries

### Manifest

UTF-8 TOML; one document, no includes, environment interpolation, external references or user code. The vocabulary below is closed: unknown members, type mismatches, duplicate keys, unsupported format/version and malformed declarations refuse the whole pack. Maps are unordered. Identifiers for packs, files and sources match `[a-z][a-z0-9_-]*`; literal config keys need not be identifiers. Strings are case-sensitive. All listed members are required except where marked optional.

| Location | Data and meaning |
|---|---|
| Root | `pack` is the integer `1`. `id` identifies the tool's pack; `revision` is an integer `1..4294967295`, advanced on publication of a changed pack. `engine_min` is the inclusive minimum deburr version. No embedded digest field. At least one `source` and one `file`. |
| `tool` | `upstream` is a nonempty repository identifier (attribution, not a URL to load); `versioning` is `semver`, `calver` or `numeric` (labels only: all use the existing numeric dotted kernel order, **not** SemVer prerelease ordering). `on-unknown` = `ignores`, `warns` or `rejects`: the upstream tool's documented/observed response, not an instruction to suppress a deburr finding. Use the [S6 evidence](https://github.com/deburr-dev/deburr/issues/53) for first-party defaults; don't infer behaviour from a hash or from spelling. |
| `tool.probe` (optional) | Exactly `{ bin = "hx", args = "--version" }` in shape. `bin` matches `[A-Za-z0-9][A-Za-z0-9._+-]*`; `args` is exactly one of `--version`, `-V`, `version`, `-v`, passed as **one** argument, never to a shell. No additional args, paths, stdin, environment or timeout knobs. Absence means no pack probe. This is data only: host policy (including CI, `--locked`, `--no-probe`, environment scrub, 2 s / 4 KiB bounds) remains [D-0005](../spec/decisions.md) and [design §7](../design/01-definitions-freshness.md#7-version-awareness-on-the-machine). |
| `coverage` | `verified = [lo, hi]`, exactly two version strings, inclusive, `lo <= hi`; one verified release is `[v, v]`. Every release in the claimed interval must be covered; don't infer an interval from two samples. `evidence` = `reviewed`, `oracle` or `derived` (defined below). |
| `source.<id>` | `kind` = `docs`, `source` or `schema`; `rev` = nonempty pinned upstream commit or release tag, not a moving branch; `watch` = nonempty set of repository-relative file paths at that revision. Paths use `/`, no empty, `.` or `..` segments, `:` or `#`. References are never fetched or executed by the loader. |
| `file.<id>` | `format` names the config parser (`toml` initially; no admission for an unsupported parser). `match` = nonempty set of path patterns, and `root` = a table schema. Each pattern matches the whole layout-relative path, case-sensitively; optional first segment `{config}` or `{home}` anchors at that symbolic root. Otherwise anchor at the selected project root. `/` separates nonempty segments, `*` matches zero or more non-`/` characters within one segment. No `**`, `.`/`..`, absolute paths or other expansions. The engine supplies the layout; ambiguous matches are not resolved by declaration order. |

Evidence is the **weakest covered table**, not a score or a trust privilege. `reviewed`: a person checked each table against its pinned source. `oracle`: fixtures agree with the actual tool throughout the range (clean accepted, strict-tool typos rejected, otherwise compare the tool's documented response). `derived`: the tables regenerate byte-for-byte from pinned upstream machine inputs. Use the order `reviewed < oracle < derived` for the common badge; generated tables mixed with hand-reviewed tables cannot claim `derived` for the pack. The manifest declares this badge; a successful parse does not grant it. Human review, regeneration and real-binary jobs establish it outside `check`.

### Schemas and lookup

Start at `file.<id>.root`. A schema is a shorthand string or a TOML table with **exactly one** of `type`, `enum`, `any`, `item`; as a convenience, `key`, `each` or `open` without a constructor implies `type = "table"`. A schema's constructors are:

| Constructor | Accepts |
|---|---|
| `type` | `bool`, `int`, `float`, `string`, `datetime`, `null`, `table`, `free`. Match the parsed node kind, no coercion; `bool` is not `int`, and `int` is not `float`. `null` is useful only on a projection with nulls. Optional inclusive `min`/`max` are TOML integers on `int` only; if both exist, `min <= max`. Other constraints, including named string formats, are not part of this vocabulary; never silently drop one. |
| `item` | Array, including an empty array; apply its schema to every element, including inline tables and arrays of tables. `"[int]"` is `{ item = "int" }`; bracket shorthand recurses, contains no spaces and ends in a `type` token. `"[free]"` still requires an array. |
| `enum` | Nonempty set of distinct literals, all strings, all booleans, or all signed 64-bit integers. Exact typed membership, no case folding. A different kind is a wrong type; the right kind outside the set is a bad value. |
| `any` | Array of at least two distinct schema alternatives. Accept if **any** accepts, without publishing findings from failed branches. On failure report a wrong type if no alternative admitted the outer kind, otherwise a bad value; branch order cannot select a message or fix. Unions may contain enums and array items. Alternatives describe values: field annotations (`since`, `removed`, `deprecated`, `doc`, `secret`) are illegal anywhere inside alternatives; annotate the union field itself. |

For a structured table, `key` is a map of exact decoded key strings to field schemas. `each` is one optional fallback field schema for an otherwise unmatched immediate key; it does not consume multiple path segments. `open = true` means `each = "free"`; absent/false means no fallback unless `each` is given. Supplying both `open` and `each` is an error. A bare `"table"` is a **closed empty** table, not an unchecked dictionary. To constrain only the outer kind, use `{ type = "table", open = true }`. A `free` field skips the value and its whole subtree; malformed file syntax is still reported. Extra keys on schema objects are errors, but `key.type`, `key.src`, `key."a.b"` and `key."*"` are ordinary literal config keys, never pack directives.

Require a `src` on the root and on each table declaring `key` or a non-free `each`. `src = "<source-id>:<watch-path>[#<anchor>]"` resolves in the named source's pinned revision (`#`, if present, needs a nonempty fragment). Each field, including a kind-only or free field, is justified by its enclosing table's citation unless it supplies a more specific `src`. Input with an unknown source id or a path not in that source's `watch` set is refused. Do not make guessed tables appear complete: use an explicitly open remainder when the source only establishes some keys.

For example, these are additional declarations under the fictional root above. The path often written `language-server.*` has one literal segment and one wildcard; a user key called `a.b` stays one segment. An exact child shadows `each` even when the exact child fails validation; no retry as a wildcard.

```toml
# Additional lines in [file.config.root]:
key.keys = "free"
key.mode = { any = [{ enum = ["auto", "off"] }, "bool"] }
key.token = { type = "string", secret = true }
key.old = { type = "string", since = "1", deprecated = { since = "2", use = ["new"], note = "Renamed" }, removed = "3" }
key.new = { type = "string", since = "2" }

[file.config.root.key.language-server]
src = "s:config.md#servers"

[file.config.root.key.language-server.each]
src = "s:config.md#server"
key.command = "string"
key.args = "[string]"
```

Fields (values of `key` or `each`) may have `since`, `removed`, `deprecated`, `doc` (nonempty text), `secret` (boolean, default false). `since` includes its version, `removed` excludes it; if both exist require `since < removed`. `deprecated` has required `since`, optional `use` (nonempty array of exact root-relative key segments, a suggested replacement, not permission to execute or automatically edit) and optional nonempty `note`. Its start must lie inside the field's lifetime. Before introduction report needs-newer; at or after removal report removed, not deprecated. Versions are the [kernel's numeric dotted versions](../spec/kernel.md), components `u64`; malformed pack boundaries are *pack errors*, not unknown user versions. An unknown installed version uses `hi` with assumed standing. Only the kernel's table-dependent findings weaken outside range. `free` may be marked secret but must not carry lifecycle constraints: the walk cannot promise both a finding and an unchecked subtree.

`secret = true` covers the entire value including descendants. No value-derived snippets, excerpts, labels, suggested edits or surrogate displays of that value on **any** surface. Report the key, span and expected kind without the value. Redact at diagnostic construction and prevent downstream renderers from re-reading a protected span; if syntax recovery cannot safely identify what may be shown, omit source excerpts rather than expose them. This is L7, not secret detection.

### Canonical pack bytes

The compiled document is the manifest object above in JSON, **not** a Rust serialization or a JSON envelope around TOML. Use these steps in order for format 1:

1. Parse and validate. Preserve decoded strings exactly (no Unicode normalization). Maps retain their decoded keys. Integers are mathematical integers, not IEEE doubles. `rev`, paths, ids, docs, all source records and citations are identity-bearing. Comments, whitespace, filesystem location, BOM/trivia, spans, current tool version, pack source (`embedded`/`local`), pins and approvals are not fields. No self-digest.
2. In every schema position lower `"T"` to `{"type":"T"}`, and array shorthand to nested `item` objects. Materialize inferred `type:"table"`. Lower `open:true` to `each:{"type":"free"}`; discard `open:false`, `secret:false` and empty `key` maps. No other defaults are inserted. A required table citation stays on that table; do not copy it into every field. Omitted optional members stay absent. Normalize **version** strings (`engine_min`, verified endpoints, field and deprecation boundaries) to dot-joined minimal unsigned decimal components without trailing zero components, keeping one `0` for zero. Do not normalize upstream revisions as versions.
3. `watch`, `match`, `enum` and `any` are sets: recursively canonicalize their elements, refuse duplicates by their resulting bytes, then sort by unsigned lexicographic order of those encoded JSON element bytes. Other arrays are sequences: preserve the two verified endpoints and the order of the segments of `use`. Reordering a map never affects the result. No semantic rewriting of alternative expressions or redundant explicit citations is required.
4. Write one UTF-8 JSON value, no BOM, spaces or trailing LF. Sort object keys by the unsigned bytes of their **decoded UTF-8**, not by escaped spellings, locale or UTF-16. Use `,` and `:` without padding, lowercase `true`/`false`, minimal decimal integers (zero `0`; no `+`, leading zeros, exponent or fraction). Strings: enclose in `"`; escape quote and backslash as `\"` and `\\`, every U+0000–001F as `\u00xx` with lowercase hex (including LF as `\u000a`), nothing else. No floats in the manifest, even though `"float"` is a config type. SHA-256 hashes exactly this byte sequence; render the 32 digest bytes as 64 lowercase hexadecimal digits in byte order.

For the first, complete example, the exact preimage is the single line below **without** its display newline (405 bytes). Expected digest: `d86b5cd30b0725c29b8b25d63c6c45131db46dcaa551d773518cbbc3095c16c2`.

```json
{"coverage":{"evidence":"reviewed","verified":["1","1"]},"engine_min":"0.1","file":{"config":{"format":"toml","match":["{config}/demo.toml"],"root":{"key":{"rulers":{"item":{"type":"int"}}},"src":"s:config.md","type":"table"}}},"id":"demo","pack":1,"revision":1,"source":{"s":{"kind":"docs","rev":"v1","watch":["config.md"]}},"tool":{"on-unknown":"warns","upstream":"example:demo","versioning":"numeric"}}
```

### One read, two digest uses

| Consumer | SHA-256 preimage | Consequence |
|---|---|---|
| Local `[[pack]].sha256`, recorded approvals; digest shown when authorizing the file | Exact local file bytes, **before** TOML decoding | `sha256sum mytool.toml` gives the pin. A comment-only change breaks it. The host reads once, gates the actual buffer (id and compatibility from that input), and never reopens the path to compile a different file. |
| `Admitted.digest` for selection; selected-pack `sha256` in footer/diagnostics | Canonical **compiled** bytes | Different author spellings can yield the same rules and identity. Embedded and local copies of those rules report the same `sha256`; `source` distinguishes them. A reported canonical hash is **not** a TOML pin. Label the two hashes by purpose wherever both are shown. |

This preserves the accepted [local trust RFC](2026-12-04-local-packs-and-trust.md): compatible embedded packs are trusted by the build; kernel `admit` for a local candidate sees the **file** digest. An incompatible file, mismatched pin or unapproved noninteractive candidate is never silently trusted. Only a structurally valid, admitted pack participates in kernel `select` (local, then revision, then canonical digest, highest wins). Neither input changes the ranking function. Refusal does not remove the embedded copy or turn an incomplete run into success. Compiling a candidate has no effects and is not itself permission to use it.

`deburr-syntax` produces the spanned tree; `deburr-model` checks the manifest and compiles the canonical bytes, reporting errors against the author's TOML spans. The walk in `deburr-engine` consumes only admitted typed data. `deburr-host` supplies bytes, approvals and the bounded probe via ports; the edge embeds compiled packs from the same compiler. No network client, registry, side effects during `check`, or execution of source/watch data is introduced. A compiled artifact given to a loader must decode to the stated vocabulary, pass structural and compatibility checks and equal its canonical encoding byte-for-byte; do not blindly deserialize an admitted type.

## Compatibility and reversibility

There is no existing deburr format to migrate. Old griplint packs are **not** format 1; reject a missing or unknown `pack` number, don't guess from the file extension or silently reinterpret old rules. Unknown schema constructs are errors even if `engine_min` would otherwise pass. New syntax that changes interpretation or the canonical bytes for a valid existing input requires a new format number, not a patch to the printer. Updating pack data changes the canonical digest (and normally the revision); local TOML edits also change file pins/approvals. Do not automatically repin or approve.

## Alternatives

- **Hash raw TOML for everything:** simple `sha256sum`, but reindenting a pack changes the reported identity and selection tie-break. **Hash compiled bytes for everything:** stable reporting but a modified pinned file can pass the old byte pin. Two explicit uses preserve both guarantees at the cost of teaching authors which digest to copy.
- **Interpret JSON Schema directly:** attractive for generated tools such as starship; doesn't describe tool matching, verified releases, provenance, offline trust or upstream unknown-key behaviour. Import pinned data into this closed vocabulary instead; report unsupported constructs, never fetch a `$schema` URL.
- **Keep flat dotted section strings and `_free`:** short for hand editing, but loses whether `a.b` is one key or two and makes metadata collide with real names. TOML nesting plus separate `key` and `each` costs some header text; it needs no pattern language and works inside arrays as well.

## Evidence and rollout

**S3: not as short by physical lines in the measured form.** Measured against all table declarations and fields in the three [predecessor files at `c005e52`](https://github.com/gripsack-dev/gripsack/tree/c005e52ef26642fae8b5289609fffca5291b7ea7/crates/griplint/packs) (`353d4500^`). These are complete *mechanical syntax ports for sizing*, parsed as TOML, not three reviewed deburr packs.

| Pack | Old lines → proposed lines | Old bytes → proposed bytes |
|---|---:|---:|
| helix | 116 → 123 | 4,826 → 3,543 |
| starship | 1,074 → 1,182 | 35,346 → 30,919 |
| alacritty | 94 → 117 | 3,474 → 3,735 |

Counting convention: physical lines including blanks/comments, UTF-8 bytes including final LF. The ports use the same 22-line manifest prefix through `file.config.match`, one blank, header and `src` per structured table, one `key.<name> = ...` line per field. `types` becomes a scalar/`any`, `choices` an `enum`, untyped arrays `[free]`, unconstrained table values explicitly open tables, `_free` sections fields of type `free`. Existing comments were not counted twice: old counts include them, ports use no comments. The port cites the pinned **predecessor** for each table and uses a single-release range and sample tool metadata for sizing, not as upstream evidence. More source files, verified bounds, annotations and comments can cost more. The result does not establish the shortest possible spelling, equal lint behaviour, or accuracy for a real release.

A separate inventory of all 23 old manifests found six `types` tokens (array, boolean, float, integer, string, table), string choices, free rules/sections, whole-section type rules, and one undated rename (`tuicr.export_legend`). The shapes fit; the old prefix ranges, bare versionless rename and uncited tables are **not evidence** for new boundaries or badges. Research the rename date rather than invent one. TOML, JSON and YAML occur in the old corpus: format vocabulary is not parser delivery. The new `each`, union-of-enum example and `[int]` demonstrate expressiveness beyond the old inputs. Hand-reviewed ports and fixture parity across all 23 are **not established** by this spike.

After owner acceptance:

1. [#14](https://github.com/deburr-dev/deburr/issues/14): compiler and embedded loader. Check the exact bytes/digest above; vary declaration order, line endings, shorthand, version aliases and union order; change a bound, `secret`, citation, literal dotted key or ordered path and require a different preimage. Include non-ASCII key order, escaping, large integers and invalid duplicate alternatives after normalization. Reject invalid packs with spans and no partially admitted pack.
2. [#16](https://github.com/deburr-dev/deburr/issues/16), [#18](https://github.com/deburr-dev/deburr/issues/18), [#19](https://github.com/deburr-dev/deburr/issues/19): matched/unmatched files, wildcard typo versus literal shadow, free subtree, enum/union, wrong array item span, source-backed tables. Port the owner's packs with the minimum fixtures; obtain real unknown-key observations, not synthetic spike metadata. [#20](https://github.com/deburr-dev/deburr/issues/20) covers per-pack laws.
3. [#25](https://github.com/deburr-dev/deburr/issues/25): fixtures below/on/above each lifecycle boundary and for assumed/unverified standing; exercise redaction on wrong types, syntax excerpts and fixes across enabled surfaces. [#33](https://github.com/deburr-dev/deburr/issues/33): raw file hash versus canonical footer, change only a comment, change a pinned rule with a prior approval, incompatible-but-pinned refusal, ties and discovery-order independence. Neither trust nor evidence is established by passing a digest golden alone.

## Unresolved questions

None blocking implementation. S3 did not achieve physical line parity; the owner chose explicit table citations and reproducible compiled identity over that target.

## Decision log

- 2026-12-05: drafted for [#11](https://github.com/deburr-dev/deburr/issues/11); no implementation or owner decision.
- 2026-12-05: [groomed](2026-12-05-pack-format-1-grooming.md); separated local pins from compiled identity, specified the exact hash vector and recorded S3's negative line-count result. Remains draft.
- 2026-12-05: **accepted by the owner** for the pack reader and first-party definitions, with the measured authoring overhead. Implementation is tracked in [#14](https://github.com/deburr-dev/deburr/issues/14).
- 2026-12-05: the format-1 compiler and embedded loader are implemented in
  `deburr-model`. The exact compiled-byte vector and five embedded packs are exercised.
  Loading and approving a user-supplied file remains the separate local trust implementation.
  The current compiler and loader share an operational limit of 127 nested canonical JSON
  containers, including shorthand expansion. Deeper schemas are refused, not truncated
  or admitted with missing fields. This is a resource limit of this implementation.
