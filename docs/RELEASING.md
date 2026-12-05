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
   scripts/release verify       # both checksums, archive layout/modes, static x86_64 ELF, --version
   ```
   (The Buildbot `package` gate produces the same files; prefer its output if you qualified there.)
   The release profile requests symbol stripping at link time. `prepare` remaps checkout,
   Cargo cache, target and sysroot paths and refuses custom `RUSTFLAGS`. This keeps builder
   paths out of the binary; it does not make different host linkers bit-for-bit equivalent.
6. **Tag and upload** (the owner, or an agent only when asked):
   ```sh
   git tag -a v<version> -m "deburr <version>"
   git push origin v<version>
   gh release create v<version> dist/deburr-<v>-x86_64-unknown-linux-musl.tar.gz \
      dist/deburr-<v>-x86_64-unknown-linux-musl.tar.gz.sha256 dist/SHA256SUMS \
      --title "deburr <version>" --notes-file <(sed -n '/^## \[<version>\]/,/^## \[/p' CHANGELOG.md | sed '$d') \
      --prerelease      # until 1.0
   ```
7. **Check the public install** in a fresh directory: download the asset and sidecar, verify with
   `sha256sum -c`, then run the hosted installer with `--version <version> --prefix "$tmp/bin"`
   and check `"$tmp/bin/deburr" --version`. In `deburr-dev.github.io`, run
   `python3 scripts/test_install.py /path/to/deburr-<v>-x86_64-unknown-linux-musl.tar.gz`.
   Only after the exact-tag install succeeds, advance `published_version` in that site's
   `install.sh`, rebuild and publish the site, and repeat the curl install without `--version`.
   For 0.1, also run the Gripsack consumer check below.
8. **Close the milestone** on GitHub.

Never tag a commit that has not passed both the gate and Buildbot. Never move or overwrite a
published tag or asset. Never publish to crates.io.

## Gripsack 1.0 consumer check (once 0.1.0 is published)

Use the actual qualified tarball as the expected digest:

```sh
python3 scripts/verify_gripsack_release.py dist/deburr-0.1.0-x86_64-unknown-linux-musl.tar.gz
```

This **post-publication** check locks the named GitHub tag in a temporary home/project,
checks asset/strip/command/libc inference, then verifies `grip run -- deburr check` on
a clean input, a typo with a byte span, and an incomplete check. Two real `plan --json --locked`
frames exercise a winning environment layer, a `[files]` copy and an unsupported block.
It never calls `apply`.
Pass `--grip /path/to/grip` when the system default is not Gripsack 1.0. The first
lock may download; this command is not an offline product qualification gate.

For a user's workspace, the equivalent `gripsack.toml` declaration is:

```toml
[tools]
deburr = "github:deburr-dev/deburr@v0.1.0"
```

The `v` matters: this names the exact tag, including a GitHub prerelease. A bare numeric
version or an unversioned declaration skips prereleases. Run `grip lock` once to resolve it.
With the [Gripsack 1.0 selection rules](https://github.com/gripsack-dev/gripsack/blob/8ff37fb41b1b61e1fa1f38b0746aff4f1a6e0d2a/docs/spec/select.md),
`deburr-0.1.0-x86_64-unknown-linux-musl.tar.gz` is the Linux x86_64 musl asset. Neither its
`.sha256` sidecar nor `SHA256SUMS` is a candidate. The archive has one directory named after
the asset without `.tar.gz`; directly inside are `deburr`, `LICENSE` and `README.md`. Only
`deburr` is executable. Check the generated `gripsack.lock`: the tool's platform entry should
name the archive URL and record `strip = 1` and the single command `deburr` at `deburr`.
No `asset` or `bin` override should be needed.

Keep the resulting lock alongside the manifest. In CI, stop if it is stale:

```sh
grip lock --check && grip run -- deburr --version   # expect: deburr 0.1.0
```

Once `check` ships, run `grip lock --check && grip run -- deburr check <fixture-path>` with
a known-good config and a known-bad one; check the child's output and exit status. Gripsack's
lock creation or first run may fetch an asset; `grip lock --check` does not fetch, and
`deburr check` itself stays offline and writes nothing. This tests launching a pinned tool,
not a Gripsack hook. A future pre-apply hook requires a separate RFC.
