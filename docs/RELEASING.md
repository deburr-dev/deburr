# Releasing deburr

Local-first (owner decisions D6 and `SHARED-BUILDBOT-CI-PLAN.md`): the owner's machine and local
Buildbot qualify a release; GitHub holds the source and the uploaded assets. No GitHub Actions.

**Honest status before 1.0.** Releases are **unsigned**. Integrity is a SHA-256 checksum published
beside each asset; it proves the download matches what was uploaded, not who built it. There is no
signing key, no attestation and no crates.io publication. Linux x86_64 only (static musl). Signing
may be added later without serializing development (plan decision 13); it is not a prerequisite.

## Steps

1. **Milestone ready.** Its issues are closed on `main`; unfinished ones moved to the next
   milestone or `Later` with a note (GOVERNANCE.md).
2. **Version and changelog in one commit.** Bump `version` in the root `Cargo.toml`
   (`[workspace.package]`), update `Cargo.lock` (`cargo check`), add the `CHANGELOG.md` section,
   bump `.ci/pilot.json` `version` to match (Buildbot refuses a mismatch).
3. **Gate locally:** `scripts/gate`. It must say `GATE OK` (full, not `--fast`).
4. **Qualify on Buildbot** (the standing authority): freeze the exact commit and run the `deburr`
   gates `test`, `proofs`, `tauten`, `package` per `ci-infra` (`python3 -m ci_infra freeze/qualify`;
   see the ci-infra docs). Every gate must pass on that commit.
5. **Build the assets from the gated commit** (clean tree):
   ```sh
   scripts/release prepare      # dist/deburr-<v>-x86_64-unknown-linux-musl.tar.gz, .sha256, SHA256SUMS
   scripts/release verify       # checksum, static link, `deburr --version`
   ```
   (The Buildbot `package` gate produces the same files; prefer its output if you qualified there.)
6. **Tag and upload** (the owner, or an agent only when asked):
   ```sh
   git tag -a v<version> -m "deburr <version>"
   git push origin v<version>
   gh release create v<version> dist/deburr-<v>-x86_64-unknown-linux-musl.tar.gz \
      dist/deburr-<v>-x86_64-unknown-linux-musl.tar.gz.sha256 dist/SHA256SUMS \
      --title "deburr <version>" --notes-file <(sed -n '/^## \[<version>\]/,/^## \[/p' CHANGELOG.md | sed '$d') \
      --prerelease      # until 1.0
   ```
7. **Check the public install by hand:** download the asset, `sha256sum -c`, run `deburr --version`.
8. **Close the milestone** on GitHub.

Never tag a commit that has not passed both the gate and Buildbot. Never move or overwrite a
published tag or asset. Never publish to crates.io.
