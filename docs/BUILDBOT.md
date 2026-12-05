# Buildbot qualification for deburr

deburr is registered in `ci-infra` (branch `deburr`, worktree `~/workspace/ci-infra-deburr`) as
project `deburr`: builder `deburr-linux-x64-pilot`, scheduler `deburr-qualified-pilot`, trusted
repository `https://github.com/deburr-dev/deburr.git`, profile `linux-x64-trusted-pilot`
(policy `PLATFORM-LINUX-X64-2026-10-09`). The gates are in `.ci/pilot.json`; each calls
`scripts/local_ci.py <gate>`, which runs a `compose.yaml` service built from `docker/Dockerfile`.

| Gate | Runs | Same without Docker |
|---|---|---|
| `test` | offline dependency policy (architecture self-test and graph check, cargo deny), fmt, clippy `-D warnings`, `cargo test`, RFC front matter, docs checks | `scripts/gate --fast` (first half) |
| `tauten` | `cargo tauten check`, baseline must be empty | `cargo tauten check` |
| `proofs` | `scripts/proofs` (Lean theorems, axiom audit, vector drift) and kernel mutant calibration | `scripts/proofs`, `python3 scripts/kernel_mutants.py` |
| `package` | `scripts/release prepare` and `verify`: static x86_64-unknown-linux-musl tarball, `.sha256`, `SHA256SUMS` in `dist/` | `scripts/release prepare` |

## Prepare the worker before qualification

Use the same Docker daemon and worker `CI_UID` / `CI_GID` for setup and gates. Fresh candidate
checkouts share the prepared `deburr-cargo` volume (override `DEBURR_CARGO_VOLUME` for isolation).
The worker needs writable Cargo/target/Lake volumes and checkout. Bootstrap is the **networked**
step, not a Buildbot gate:

```sh
docker compose build bootstrap       # repeat when the worker image inputs change
docker compose run --rm bootstrap    # fetch locked crates and refresh the RustSec database
```

Repeat the fetch for a new lockfile or before the advisory cache ages past seven days. The four
qualification services use the prepared local image, disable the network and use Cargo offline.
Missing or stale advisory data is a failure, not a reason to skip `cargo deny`.

## Status (what was and was not done on 2026-12-04)

- **Done:** the ci-infra change is committed on branch `deburr` and its 76 tests pass (73 existing
  plus 3 for the registration). `.ci/pilot.json` validates against ci-infra's profile validator.
- **Not done, on purpose:** the live `bbci-*` controller and worker were not touched. They were
  running other projects' builds, and ci-infra has **no hot reload**: the controller reads
  `ci_infra.projects` from the service image baked at `up --upgrade`, which refuses to run while the
  installation is running or has incomplete build requests.
- **Not done:** the `deburr-gate:local` image was not built (the machine was at load 65 with the disk
  at 96 percent). The Dockerfile and compose services were validated only with `docker compose config`.
  Expect to fix small things on the first `docker compose build`; `scripts/gate` is the verified path.

**2026-12-05 update ([#42](https://github.com/deburr-dev/deburr/issues/42)):** The image built
and its caches bootstrapped. All four `scripts/local_ci.py` gates passed on a clean checkout of
`c725341`: the network-disabled `package` service produced and verified the static archive.
This validates the worker image and compose commands, not a candidate submitted to the live
controller. Deployment and the first controller-issued qualification still belong to #7.

## Owner steps to deploy (when the installation is idle)

1. Merge the ci-infra branch the way ci-infra normally lands changes (it commits to `main`
   directly; there are no remote branches). From `~/workspace/ci-infra`:
   `git merge deburr`. Note `main` there currently has uncommitted changes in `ci_infra/storage.py`
   and `tests/test_storage.py` that are not part of this work.
2. Wait until no builds are running and no request is incomplete (`python3 -m ci_infra status <candidate>`
   for anything in flight; resume or finish them first).
3. Stop the installation: `python3 -m ci_infra down`.
4. Select the new service code (builds a new service image tagged `owner-ci-pilot:<adapter digest>`,
   keeps identities and credentials): `python3 -m ci_infra up --upgrade`.
5. Check that the controller lists the new builder `deburr-linux-x64-pilot` at its web UI.
6. Prepare the image and caches as above, then run the gates by hand:
   `cd ~/workspace/deburr && python3 scripts/local_ci.py test && python3 scripts/local_ci.py tauten && python3 scripts/local_ci.py proofs && python3 scripts/local_ci.py package`.
7. Qualify a commit: from a clean, committed checkout of `deburr-dev/deburr` on a local branch whose
   `origin` is the trusted URL: `python3 -m ci_infra freeze <checkout>` then `python3 -m ci_infra qualify <checkout>`
   (or `submit <candidate>`); `status <candidate>` / `watch <candidate>` to follow it.
8. To make it a merge requirement, enable branch protection on `main` requiring the status
   `local-practical-qualification` once the Buildbot posts it for deburr (gripsack's arrangement). Nothing posts
   it yet; this is the owner's decision.

## Known gaps

- Cargo tools in `docker/Dockerfile` are version-pinned, not artifact hash-pinned; the elan
  bootstrap downloads its installer.
- No fuzz, oracle or corpus gates exist yet (no parsers or packs yet).
- Signing is not part of the pre-1.0 release (docs/RELEASING.md).
