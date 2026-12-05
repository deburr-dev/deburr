---
name: deburr-pack-author
description: Author or refresh a cited, versioned dotfile pack in deburr pack format 1.
---

# Author or refresh a pack

Use the [format 1 RFC](../../../docs/rfcs/2026-12-05-pack-format-1.md) for the
complete author file, lowering rules and digest vector. A new tool needs an
accepted pack request. Corrections to an existing pack have standing acceptance
only under the [pack data rule](../../../GOVERNANCE.md#standing-acceptance-for-pack-data).

## Establish what the tool accepts

1. Identify the real config paths and which tool releases you can verify. Start
   with one release, not a guessed major-version range.
2. Pin the published schema or generated defaults at that release. Where they
   cannot answer a question, use the tool's parser source, then versioned docs.
   Record relative paths in `source.<id>.watch`, and the commit or tag in `rev`.
   Treat old griplint tables as a research index, not upstream evidence.
3. Try a known-good file, a one-key typo and a wrong type with the actual tool
   in an isolated config directory. Record the version, command, diagnostic and
   whether it kept the other settings. A zero exit alone doesn't distinguish
   an ignored key from falling back to the default config.

## Write `packs/<tool>/pack.toml`

- Start from the RFC's complete example. Set `pack = 1`, pack `id`, `revision`,
  minimum engine version, `tool`, `coverage`, pinned `source` and `file` records.
  Match the layout-relative path, not every file called `config.toml`.
- Use `file.<id>.root` for the file schema. Cite the root and every structured
  table with `src = "<source-id>:<watch-path>[#anchor]"`. Never guess a key.
- Put literal field names under `key`; `key."a.b"` denotes **one** name. Use
  `each` for a map of user-chosen names with the same schema, `free` for an
  unchecked subtree, or `open = true` for the unenumerated remainder of a
  partially known table. A bare `table` is closed, not a free-form map.
- Use `"[int]"` for an array of integers, `enum` for exact typed choices, `any`
  for alternatives. A string that looks numeric is not an integer. Preserve
  version boundaries only when sourced. Mark secret values `secret = true`;
  never use real credentials in fixtures.
- Set the verified interval and evidence badge to what the **weakest** table
  justifies. `reviewed` requires a source check, `oracle` real-tool agreement,
  `derived` reproducible regeneration. Changing watch paths or a source revision
  changes compiled identity. Advance the data revision for a changed release;
  a local file pin is a hash of the source bytes, not the compiled digest.

## Review fixtures before landing

Under `packs/<tool>/fixtures/<case>/`, use the real config basename, an
`expected.json` in [diagnostics/v1](../../../docs/rfcs/2026-12-05-diagnostics-and-wire.md)
and a `tool_version` where needed. Cover clean, typo key, wrong type, bad choice,
free-form, unknown section, older and newer versions, unmatched file and syntax
error. Account for inapplicable cases explicitly. Add a regression for every
false positive; include one case per source-backed quirk.

Check that offsets slice the offending **bytes**, not just the right line.
Verify that a free subtree or an unmatched path does not cause a finding, and
that version standing alone doesn't fail the run. Inspect human and JSON output,
including fixes, for leaks using a synthetic secret. Run the loader, fixtures and
pack laws when implemented. Until those exist, do not bless hand-written output
as observed engine behaviour, or mark the pack shipped.

For a refresh, link the upstream change and existing refresh issue, review
the regenerated diff and re-run affected fixtures. Do not bump a verified
range just because upstream published a release.
