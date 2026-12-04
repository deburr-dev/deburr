---
name: deburr-pack-author
description: Author or refresh a pack (placeholder until pack format 1 lands)
---

# Pack author (stub)

Pack format 1 is an RFC in M1; this skill is rewritten from griplint's author skill then. Rules that
already hold:

- Research order: published schema, tool source, docs. **Never guess a key.** Cite a `src` per table.
- Partial coverage beats wrong coverage: declare free-form sections `free`.
- Minimum fixtures per tool: clean, typo-key, wrong-type, bad-choice, free-form, unknown-section,
  version-older, version-newer, ignored-file, parse-error. Real basenames. Golden output.
- Record what the tool does with an unknown key (ignores / warns / rejects) and how you know.
- A false positive is closed only with a fixture that reproduces it.
