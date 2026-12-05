---
rfc: "2026-12-05-first-party-version-probes"
title: "First-party version probes and project target versions"
status: draft
implementation: not-started
authors:
  - codex
created: 2026-12-05
updated: 2026-12-05
issue: https://github.com/deburr-dev/deburr/issues/25
milestone: "0.2.0"
supersedes: []
superseded_by: []
blocked_on:
  - "Owner: accept the project-file lookup and the fail-closed, embedded-only native probe boundary?"
---

# RFC: First-party version probes and project target versions

## Summary and motivation

A project can target a different tool version from the one installed on the machine doing the check. When neither the caller nor the project names a version, `check` may ask the installed tool. The name `hx` and the argument `--version` constrain the **request**, not the program's effects. A replacement executable, launcher or ordinary tool startup can still use the ambient user's files and network.

**Already settled:** [#25](https://github.com/deburr-dev/deburr/issues/25) and [version awareness §7](../design/01-definitions-freshness.md#7-version-awareness-on-the-machine) order the sources; [D-0005](../spec/decisions.md#d-0005-owner-2026-12-04-q4-q9-and-q10-settled-as-recommended) settles the default and prohibitions; [D-0011](../spec/decisions.md#d-0011-2026-12-05-bounded-version-probes-56-s7) measures banners and bounds. [Pack format 1](2026-12-05-pack-format-1.md#manifest) specifies the optional basename and single literal argument. The [wire RFC](2026-12-05-diagnostics-and-wire.md#diagnostics-frame) already names the four sources. The [architecture](2026-12-04-architecture-and-tiers.md) and [trust](2026-12-04-local-packs-and-trust.md) RFCs do not grant the child a network, write or command-line capability.

**Proposed here:** where and how to declare the project version, precisely when a local installation represents the target, and what the host must isolate *before* running a program. No new flag, wire value, pack field, registry, shell, daemon or cache. This is not a change to per-key lifecycle or severity.

## Observable behaviour

The current CLI accepts `--tool-version helix=25.07` or a request's `tool_versions`, but does not read project target versions or run probes. With this proposal:

```toml
# deburr.toml in the invocation's working directory
[tool_versions]
helix = "25.07"
```

`deburr check --no-probe ~/.config/helix/config.toml` would report `tool_version:"25.07", version_source:"config"` in JSON mode. Add `--tool-version helix=24.03` and the pair becomes `"24.03", "caller"`. With neither declaration, a permitted, isolated `hx --version` that reports `helix 25.07.1 (…)` yields `"25.07.1", "probe"`. If `hx` is instead a shell launcher, the pair is `null, "unknown"`, standing `assumed-version`. No fallback guesses which executable the script might have run. Unknown alone does not change a successful check into a failure.

**Project input (new).** Read at most one `deburr.toml`, relative to the invocation directory at entry, for the entire invocation including `--request -`. Do not walk up, search input trees, change into a layout root, read user-wide preferences, or merge multiple projects. Separate project roots require separate invocations. Absence is normal; a present file must be a readable regular file, not a symlink, device, socket or FIFO. Open relative to the pinned directory without following a final symlink or blocking on a special file. Limit the UTF-8 TOML document to 64 KiB. `[tool_versions]` is an optional map from pack IDs (pack-format spelling) to quoted strings; TOML numbers are not coerced. Valid IDs not matched this run cause no lookup or probe. Reject malformed TOML, duplicate keys, wrong shapes, and unsupported top-level declarations before probing (status 2; do not echo configuration values). This rule must not silently ignore `[[pack]]`: until local loading exists, refuse it as unsupported; once implemented, it is owned by the trust loader, not version resolution.

**Resolution:** for each matched tool select the first *present* source: caller (flag **or** request), project, permitted probe, unknown. Parse the entire string with the existing numeric-dotted kernel parser. A present but unparseable string, e.g. `"nightly"`, means unknown: do not substitute a lower-priority machine version for the requested target. Unlike a structural project error this is not a usage failure. Report the original valid string (preserve `25.07`), otherwise `null`/`unknown`; use the existing standing, human output and v1 fields. Cache successes **and** unknowns only for this invocation. No probe for unmatched packs, or merely to validate a declaration.

**Eligibility:** interactive on by default as in D-0005. Define interactive here as terminal stdin **and** terminal stderr at entry; redirecting stdout alone does not switch it off. Noninteractive input, `CI=true` (literal), `--no-probe`, `--locked` or request `probe:false` prevents even the executable lookup. Request `true` cannot override a prohibition. Probe only the live layout: a `home=DIR` tree describes a target, not an installation on the runner. Caller and project evidence remain usable in every mode. No probe opt-in for automation or future remote layouts in this change.

## Proof obligations

No change to the [accepted kernel](2026-12-04-kernel-lean-first.md), `Version::parse`, `standing`, `verdict`, lifecycle comparisons, or `exit_status`. The Lean version/verdict/exit theorems and Rust vector replay concern those decisions, **not** command identity, banner extraction, project discovery, OS isolation or timekeeping. Exercise resolution and the existing L3 outcome end to end; changing a kernel decision would require separate Lean-first work.

## Design and boundaries

The CLI supplies caller evidence and restrictions; the engine resolves each matched tool once and requests a closed first-party probe from the host. Only the edge opens files or creates processes. A pack pin or approval authenticates **pack data**, not permission to execute arbitrary code. Require an embedded selected pack, an exact built-in `(pack id, bin, arg)` profile, and a matching `tool.probe` declaration. A local override, even with the same id or a valid digest, is not an embedded selection. Absence or mismatch is unknown without execution.

### Which executable and which version?

Use the caller's `PATH` order only to locate the declared basename. No aliases, shell functions, alternate command names, absolute paths from a pack, or fallback to a system `PATH`. Require an absolute directory entry; if reaching the candidate would require interpreting a relative/empty entry, stop unknown. Ordinary installation symlinks may lead to the executable; pin the selected local regular file by descriptor and use that same object, with the caller's execute permission and original mount's `noexec` restrictions respected. Never check one pathname and later execute a fresh lookup. Stop on the first executable candidate: if it is a script, non-native ELF, privileged file or unsupported runtime, return unknown. Do not skip a wrapper to try a different installation, parse its contents, run a shell, invoke `ldd` on it, or special-case its manager. Execute the basename as argv[0] and the declared argument as argv[1]. This identifies the selected program's **claim**, not an authenticated upstream release.

| Embedded id | Basename / sole arg | Authoritative stdout field in the initial profile |
|---|---|---|
| `helix` | `hx --version` | First line starts `helix `, then the full version word. A revision in a subsequent word is not the version. |
| `starship` | `starship --version` | First line starts `starship `; its first word after the prefix, not a later build date or Rust compiler version. |
| `atuin` | `atuin --version` | First line starts `atuin `, then the full version word, not its revision. |
| `tuicr` | `tuicr --version` | First line starts `tuicr `, then the full version word. |

These four embedded manifests declare those commands. `strop` was measured in D-0011 but its current manifest has **no** probe; no implicit default. Match case-sensitive ASCII at column zero. The word ends at ASCII space/tab or end of line (accept LF/CRLF). Require exactly one authoritative product field across the bounded lines, at the stated position on stdout. Reject invalid UTF-8, control/escape sequences other than line endings and tab, missing/duplicate/conflicting fields, or a token the kernel does not accept: `1.2.3-rc1` is not `1.2.3`. Never concatenate stdout and stderr to manufacture a field or use stderr as a fallback. Do not display either stream, even on failure. More first-party profiles need observed stream, field and near-miss fixtures: D-0011 found yazi's labeled **second** line, lazygit's `version=` beside a git version, and `gh-dash version dev` beside a module version. None licenses a general number search.

### What the Linux host must enforce

Treat even a correctly named native executable, its loader, and its banner as untrusted. The isolation must already be in force at first target/loader instruction. Kernel and trusted local host policy are in the trust base; no claim against a compromised kernel or malicious administrator.

1. **Isolate mounts, network, IPC and processes.** One unprivileged design is a new user namespace with private mount propagation, fresh network, IPC, UTS and PID namespaces. No interfaces connected to the host, network helpers or shared IPC. Pivot into a private read-only tmpfs root and detach the old root. Bind only the pinned executable and individually allowed regular system loader/library files read-only (`nosuid`, `nodev`); no host root, whole lib trees, host home, working tree, `/proc`, `/sys`, `/run`, devices, terminals or sockets. No host-side staging directory or disk cache in `check`; build the mount tree in anonymous/private memory. Use only local supported mounts for executable/runtime discovery: no automount, network filesystem, userspace service or package lookup to satisfy a dependency. If local resolution without such effects cannot be established, stop. A missing or nonstandard interpreter/library is not an invitation to mount more of the machine.
2. **Remove capabilities and ambient handles.** Empty read-only home and working directory inside the root, minimal fixed environment (C locale, private home, no inherited `PATH`, `LD_*`, XDG/session/proxy variables), EOF stdin, independent captive stdout/stderr pipes. No other inherited descriptors or controlling terminal, including directory, socket, writable file or setup handles. Drop all capabilities including bounding/ambient sets and set `no_new_privs`. No privilege transitions. Mount setup authority must be gone before exec.
3. **Restrict system calls and resources.** A native x86_64 default-deny seccomp allowlist, rejecting other ABIs including x32, must cover the loader as well as the target. Permit only the runtime operations required by the qualified binaries in this read-only root. No sockets of *any* family, process creation (including threads in this first profile), namespace/mount changes, `io_uring`, devices, tracing, cross-process memory, privileged system APIs or descriptor brokers. Limit address space, file descriptors and CPU; use no writable backing store. Account for crash collection: `RLIMIT_CORE=0` alone does **not** prevent delivery to a host pipe helper. Without a verified way to suppress external crash handling, reject hosts configured to forward crash dumps rather than risking a host process outside confinement. Never edit a sysctl to make a probe work.
4. **Bound the whole attempt.** One monotonic **2 s wall deadline** from lookup/setup through exec, completion and pipe EOF. Count **4,096 bytes total** across both streams before decoding (exactly 4,096 is admissible; byte 4,097 rejects the entire result). Drain both incrementally, never accumulate unbounded output or wait for exit first. Require normal exit 0. On overflow, timeout, cancellation, setup/exec/read failure or abnormal exit discard the capture, close pipes, terminate and reap the entire isolated job. Supervise setup as well as the namespace init with stable process handles; killing only the foreground PID, or waiting for the child to observe `SIGPIPE`, is not a limit. No repeated attempts, unsandboxed retry or interactive recovery. Probe failures are evidence unavailable, not findings or status 2. A project file error is different.

The [network namespace](https://man7.org/linux/man-pages/man7/network_namespaces.7.html) does not remove inherited sockets or filesystem socket paths. [Seccomp](https://docs.kernel.org/userspace-api/seccomp_filter.html) is a syscall filter, not a root filesystem. Killing [PID-namespace init](https://man7.org/linux/man-pages/man7/pid_namespaces.7.html) terminates its members. See also [core dump forwarding](https://man7.org/linux/man-pages/man5/core.5.html). These are complementary requirements, not four interchangeable recipes.

## Compatibility and reversibility

Existing caller versions, wire enums and pack bytes do not change. A previously ignored `deburr.toml` can now set a target or cause a usage error; lookup root, spelling, type and refusal rules are public contracts. Native-only support deliberately trades launcher coverage for honest `unknown`. Explicit project or caller versions work where user namespaces, the syscall filter or a supported runtime are unavailable. This must not turn into an adapter that always returns unknown: success on supported ordinary installations is a release condition.

## Alternatives

- `env_clear`, a temporary `$HOME`, `chdir`, or `timeout` around `Command::output` do not prevent access to absolute paths, services or inherited handles. Read-only bind mounts of `/` still disclose private files. A process group and a byte limit applied after capture are not containment.
- A correctly configured dedicated sandbox such as bubblewrap could provide the namespace/mount portion. Running a PATH-discovered wrapper is not a security boundary; packaging, authenticating and supervising a helper, plus installing the syscall filter, would be a separate dependency decision. Docker served S7's measurement but requires a daemon and image; do not silently invoke it from `check`.
- Landlock can restrict filesystem access, but its network rights depend on [the available ABI](https://docs.kernel.org/userspace-api/landlock.html); TCP connect/bind restrictions alone do not deny all socket families, inherited descriptors or IPC. An independently qualified alternative enforcing the same contract need not produce different public output. Disabling probing everywhere would contradict D-0005.

## Evidence and rollout

**Observed, not a product implementation:** an unprivileged synthetic dynamic Linux x86_64 ELF was launched after the namespace, read-only filesystem, FD, capability and seccomp boundaries were set up. It printed a version, read a deliberately exposed sentinel, but could neither open it for writing nor create a sibling. An existing unmounted marker was invisible; IPv4 and Unix sockets and `fork` were refused. [Grooming: fixture and measurements](2026-12-05-first-party-version-probes-grooming.md#benign-isolation-experiment). No user config, real tool, shared setting or remote endpoint was exercised. This does not qualify a production launcher. D-0011's real-binary **container** measurements do not show which of those binaries can run with this narrower policy.

**Required after acceptance:**

- Exercise caller/project precedence, present-but-invalid and malformed config, different invocation/input roots, all prohibitions (including request false/true and non-live layout), no match, and repeated files for the same tool. Assert lookup count and user-visible source, standing, lifecycle diagnostic and exit for in-range, outside-range and unknown versions. No persistent state.
- On a supported unprivileged host, exercise the actual release executable with real first-party native installations and individually qualified runtime libraries; verify the table's stdout extraction and at least one positive end-to-end `probe` result. For each enabled profile retain real-banner and misleading-banner fixtures. Do not widen host access just to make an installation pass. Explicitly exercise unavailable namespaces/filter, missing loader, launcher shadowing a later ELF, and simultaneous replacement of a candidate: unknown or the pinned object, never the replacement chosen by a second lookup.
- Through the same release adapter use synthetic canaries, including pre-opened files/sockets, filesystem write/metadata attempts, socket/IPC attempts, private marker reads, a hanging program, nonzero exit after a plausible banner and `4,096`/`4,097` split across stdout/stderr. Verify no persistent changes, no background task after cancellation/timeout, bounded capture and no banner or private value in output. Include setup failure *before* target entry and parent death. No capability to pull an image, modify host settings or skip the confinement tests while claiming qualification.

## Unresolved questions

**Owner decision:** accept the one invocation-root `[tool_versions]` table and the live, interactive, embedded-native-only contract above, with unknown rather than any weaker execution path? Q4, numeric version ordering, and the wire source enum are not up for re-acceptance. Even after acceptance the technical blocker is a packaged, fail-closed Linux host adapter that enforces this boundary and qualifies real installations under it; availability of `unshare` or a fast banner in a test container is not that adapter. No sandbox dependency is approved by this draft. [#25](https://github.com/deburr-dev/deburr/issues/25) remains open.

## Decision log

- 2026-12-05: drafted and [groomed](2026-12-05-first-party-version-probes-grooming.md) against D-0005, D-0011 and the accepted RFCs. No owner acceptance or runtime implementation.
