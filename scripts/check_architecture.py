#!/usr/bin/env python3
"""Check the admitted subset of the third-party table in docs/design/02-architecture.md §2.

Tauten checks workspace layers and authority. Here we check every declared direct dependency
(including renamed, optional, target, build and dev dependencies) and every locked package,
including transitive packages that aren't enabled in this build. No network or build scripts.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"

# Actual third parties per workspace member, not permission to use planned dependencies early.
DIRECT = {
    "deburr-kernel": set(),
    "deburr-syntax": {"toml"},
    "deburr-model": set(),
    "deburr-engine": {"tauten"},
    "deburr-lsp": set(),
    "deburr-cli": {"tauten"},
    "deburr-host": {"tauten"},
    "deburr": {"tauten"},
}

# Positive list: a new network client under ANY name must fail. Review changes, don't
# regenerate this from Cargo.lock. Upgrading even a transitive crate requires review.
REVIEWED = {
    "proc-macro2@1.0.107", "quote@1.0.47", "syn@3.0.10", "unicode-ident@1.0.27",
    "tauten@0.6.0", "tauten-check-kernel@0.6.0", "tauten-macros@0.6.0",
    "toml@0.9.12+spec-1.1.0", "toml_datetime@0.7.5+spec-1.1.0", "toml_parser@1.1.7+spec-1.1.0",
    "serde_core@1.0.229", "serde_derive@1.0.229", "serde_spanned@1.1.3",
    "winnow@0.7.15", "winnow@1.0.5",
}


def differences(scope, actual, expected):
    for item in sorted(actual - expected):
        yield f"{scope}: unreviewed {item}"
    for item in sorted(expected - actual):
        yield f"{scope}: unused approval {item}"


def faults(members, locked, direct, reviewed):
    paths = {p["name"]: str(Path(p["manifest_path"]).parent) for p in members}
    yield from differences("workspace", paths.keys(), direct.keys())
    for member in members:
        # Cargo's `name` is the real package even when `rename` is set. A path is internal
        # only if it points to that workspace member, not just because the name matches.
        external = {d["name"] for d in member["dependencies"]
                    if not (d.get("path") and d["path"] == paths.get(d["name"]))}
        yield from differences(member["name"], external, direct.get(member["name"], set()))

    internal = {(p["name"], p["version"]) for p in members}
    external = set()
    for p in locked:
        key = f"{p['name']}@{p['version']}"
        source = p.get("source")
        if source == REGISTRY:
            external.add(key)
        elif source or (p["name"], p["version"]) not in internal:
            yield f"{key}: unreviewed source {source or 'path'}"
    yield from differences("Cargo.lock", external, reviewed)


def self_test():
    # An approved parser may not migrate to another crate using an alias/dev/target edge;
    # arbitrary transitive clients, path patches and git forks must not slip through.
    dep = {"name": "parser", "rename": "helper", "kind": "dev", "target": "cfg(unix)"}
    members = [{"name": n, "version": "1", "manifest_path": f"/w/{n}/Cargo.toml", "dependencies": []}
               for n in ("syntax", "engine")]
    members[0]["dependencies"].append(dep)
    members[1]["dependencies"].append({"name": "syntax", "path": "/w/syntax"})
    locked = [{"name": "parser", "version": "1", "source": REGISTRY}, {"name": "syntax", "version": "1"}]
    policy = {"syntax": {"parser"}, "engine": set()}
    if list(faults(members, locked, policy, {"parser@1"})):
        sys.exit("architecture self-test: reviewed graph refused")
    members[1]["dependencies"].append(dep)
    locked += [{"name": "unknown-client", "version": "2", "source": REGISTRY},
               {"name": "sidecar", "version": "1"}]
    locked[0]["source"] = "git+mirror"
    errors = set(faults(members, locked, policy, {"parser@1"}))
    if errors != {"engine: unreviewed parser", "Cargo.lock: unreviewed unknown-client@2",
                  "sidecar@1: unreviewed source path", "parser@1: unreviewed source git+mirror",
                  "Cargo.lock: unused approval parser@1"}:
        sys.exit(f"architecture self-test: unexpected results: {sorted(errors)}")
    print("CHECK_ARCHITECTURE self-test ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    if parser.parse_args().self_test:
        self_test()
        return 0
    metadata = subprocess.check_output(["cargo", "metadata", "--frozen", "--format-version", "1", "--no-deps"], cwd=ROOT)
    with (ROOT / "Cargo.lock").open("rb") as lock:
        errors = list(faults(json.loads(metadata)["packages"], tomllib.load(lock)["package"], DIRECT, REVIEWED))
    if errors:
        print(*errors, sep="\n", file=sys.stderr)
        return 1
    print("CHECK_ARCHITECTURE ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
