# Design grooming: Diagnostics and the wire contract (2026-12-05)

Review of the [draft RFC](2026-12-05-diagnostics-and-wire.md) for [#12](https://github.com/deburr-dev/deburr/issues/12). Verdicts below are the drafter's review of the design, not acceptance or evidence of implementation.

| Claim or construct | Verdict | Reason or change incorporated |
|---|---|---|
| A subprocess can consume the same findings as a person | agree | The worked request and two renderings share one file, finding, byte range, pack identity and status. No gripsack-specific vocabulary or linking. |
| Human heading, source, labels, notes, help and footer | tweak | Specify streams, optional location, counts and full provenance even when clean. Gutter width and prose are not parsing interfaces. Colour only on a terminal without `NO_COLOR`. |
| Stdin request is an alternative to path and version arguments | tweak | Require an exact schema, nonempty paths, one object to EOF. Resolve relative paths against cwd; reject conflicting CLI inputs rather than checking the wrong tree. |
| A request may enable a probe | disagree | A client can forbid probing but cannot lift CI, `--locked` or `--no-probe` prohibitions or supply commands. Record the version source; do not claim a detection when unknown (D-0005). |
| Every successful JSON invocation gives one machine-readable report | generalize | Both completed statuses (0 and 1) must include it. Status 2 or truncation is checker failure regardless of how many valid findings the host has seen (L6). |
| Selected pack metadata makes the result attributable | tweak | Emit selected id, revision, 64-digit canonical **compiled** SHA-256 and `embedded`/`local`. Do not substitute a TOML file hash or the path of a candidate that did not win. |
| Per-file metadata identifies the selected pack and version | agree | File path is referenced unchanged; `tool` and revision identify the selected record. An unknown version is `null`, distinct from the newest verified version used for assessment. |
| Counts describe what happened | tweak | Count emitted severities, distinct files checked and unmatched files skipped. A warning remains in the frame even if it does not fail the run. |
| Byte bounds and scalar positions describe the same location | tweak | The start is inclusive and the end exclusive, both on the original UTF-8 source. Explicitly cover CRLF, multibyte text, EOF, and null locations instead of fake `1:1`. |
| Stable rule code, optional fix | agree | Keep code and rule separate from mutable prose. Specify labels, notes, help, edit units, applicability and a non-overlapping edit set; never apply an edit during `check`. |
| Determinism follows from sorting findings | disagree | ORD proves ordering of **keys**, not stable file IDs or complete JSON. Order files and packs first, make payloads deterministic, then test byte identity on permuted discovery (L4). |
| Unknown or outside version implies a warning | disagree | `assumed` preserves base; only older/newer weaken table-dependent findings. Syntax and known removal facts do not weaken. Standing itself is informational, not a reason to fail. |
| Severity, suppression and fail threshold | agree | Use kernel `resolve` and `exit_status`; syntax is unsuppressible. Status 2 dominates even existing errors. No new kernel decision or blanket cap on user overrides. |
| Hiding the highlighted value is enough for L7 | disagree | Redact entire touched snippet/context lines, suppress unsafe fix text, and construct safe messages upstream of all renderers. On uncertain parse recovery omit the excerpt and raw parser message. |
| Keep both TOML duplicate entries and emit S002 | disagree | D-0008 reports S001 already. Recommend no second parser or matching on parser prose; reserve S002 for a suitable projection. Legal repeats are not errors. [#55](https://github.com/deburr-dev/deburr/issues/55) remains the owner's choice. |
| v1 can evolve without surprising a host | tweak | Ignore additive response members; strictly reject unsupported request options rather than overstate the check. Version breaking changes separately, publish both schemas and lock the persisted shapes when they land. |
| Proof and delivery claims | agree | The Lean claims cover decisions; Rust agrees by replay and mutation tests. Schemas, snippets, redaction, exit plumbing and parser mapping need real binary fixtures. The RFC schedules none of the later adapters early. |

**Result:** changes reflected in the RFC and its decision log. It remains `draft` / `not-started`; the duplicate-key recommendation has not been adopted.
