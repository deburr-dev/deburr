---
name: deburr-pr
description: Author deburr PRs: template and evidence contract
---

# Authoring PRs

Use `.github/PULL_REQUEST_TEMPLATE.md` (what / why / how / evidence / checklist). Title `feat:`,
`fix:`, `chore:` or `pack:`; branch `<feat|fix|chore|pack>/<slug>`; bot branches `packs/<tool>`.

Evidence contract:

- Behaviour changes: output from the real `deburr` binary, before and after, in a fenced block.
- Kernel changes: the Lean diff and `scripts/proofs` output first, then the Rust, then `lean_vectors`.
- Say which gates you ran (`scripts/gate`) and which you did not. Do not commit logs as evidence.
- `Refs #N` for partial work; `Closes #N` only in the change that lands the agreed outcome on `main`.
- Open or find the tracking issue first; wait for `accepted`. Only the owner accepts RFCs.
