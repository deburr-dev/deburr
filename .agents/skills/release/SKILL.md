---
name: deburr-release
description: Release steps (local-first, unsigned before 1.0)
---

# Release

Follow `docs/RELEASING.md` exactly. In short: milestone issues closed on `main`; version, CHANGELOG
and `.ci/pilot.json` version bumped in one commit; `scripts/gate` says `GATE OK`; Buildbot qualifies
the exact commit; `scripts/release prepare` then `verify`; the owner tags and uploads with
`gh release create --prerelease`; check the install by hand; close the milestone.

Never tag an ungated commit, move a published tag, publish to crates.io, or claim a release is
signed. Do not push tags without the owner.
