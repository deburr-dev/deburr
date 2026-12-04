# Security policy

## Supported versions

Only the latest release receives fixes. deburr is pre-1.0 and Linux x86_64 only. Releases are
**unsigned** before 1.0 and come with SHA-256 checksums (see [docs/RELEASING.md](docs/RELEASING.md)).

## Reporting a vulnerability

Report privately through GitHub's [security advisory form](https://github.com/deburr-dev/deburr/security/advisories/new). Please do
not open a public issue.

Include the `deburr --version` output, the steps to reproduce, and what an attacker gains. You
will get an acknowledgement within a week.

## Scope

In scope:

- the `deburr` binary and anything it executes. `check` has no network capability and writes
  nothing; a way to make it reach the network or write is a vulnerability;
- the version probe: only a pack-declared binary basename, one of a closed set of argument forms,
  scrubbed environment, timeout and output cap. A pack or config that makes deburr run anything else
  is in scope;
- local pack loading: a pack file admitted without its pinned sha256 or a recorded approval for
  exactly that digest, or a pin that an approval can override, is in scope (claims `ADM-*`,
  [docs/spec/kernel.md](docs/spec/kernel.md));
- disclosure of a secret value: the value of a key a pack marks `secret` must never appear in any
  output (law L7);
- a parser panic or unbounded resource use on an input file.

What deburr proves, tests and assumes is in [docs/spec/kernel.md](docs/spec/kernel.md) and
`proofs/README.md`. A way to break a stated guarantee is in scope even when it needs a hostile
local file.
