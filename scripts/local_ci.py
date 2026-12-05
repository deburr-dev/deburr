#!/usr/bin/env python3
"""Local qualification gates: thin wrappers over docker compose services.

`.ci/pilot.json` lists the gates `python3 -m ci_infra qualify` runs on the Buildbot worker, each in a
fresh committed checkout; the same commands work in any developer checkout. Nothing here publishes.

    test      offline dependency policy, fmt, clippy -D warnings, cargo test and process-file checks
    tauten    cargo tauten check with an empty baseline (compose `tauten`)
    proofs    Lean theorems, axiom audit, vector drift, kernel mutants (compose `proofs`)
    package   static x86_64-unknown-linux-musl binary, tarball, SHA256SUMS into ./dist (compose `package`)

Without Docker, `scripts/gate` runs the first three directly.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import shlex
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent


def compose(service):
    return [["docker", "compose", "run", "--pull", "never", "--rm", service]]


GATES = {
    "test": compose("test"),
    "tauten": compose("tauten"),
    "proofs": compose("proofs"),
    "package": compose("package"),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("gate", choices=GATES)
    for command in GATES[parser.parse_args().gate]:
        print("+ " + shlex.join(command), flush=True)
        if subprocess.run(command, cwd=ROOT).returncode:
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
