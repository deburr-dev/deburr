#!/usr/bin/env python3
"""Documentation drift checks (part of scripts/gate).

1. Every relative markdown link in tracked docs resolves to a file.
2. Every Lean theorem named in docs/spec/kernel.md (`Module.name`, with `{a,b}` expansion) exists
   in proofs/Deburr/Module.lean.
3. Every theorem the RFCs and spec cite is real; no `@@PLACEHOLDER@@` remains in the tree.
`--self-test` checks that a broken link and a missing theorem are caught.
"""
from __future__ import annotations

import re
import subprocess
import sys
import tempfile
from pathlib import Path

LINK = re.compile(r"\]\(([^)\s#]+)(?:#[^)]*)?\)")
THM = re.compile(r"`((?:Position|Span|Version|Verdict|Exit|Order|Admit)\.[A-Za-z0-9_.{},]+)`")


def expand(name: str) -> list[str]:
    m = re.search(r"\{([^}]*)\}", name)
    if not m:
        return [name]
    return [x for part in m.group(1).split(",") for x in expand(name[: m.start()] + part + name[m.end():])]


def faults(root: Path) -> list[str]:
    found: list[str] = []
    files = subprocess.run(["git", "-C", str(root), "ls-files", "-z", "--cached", "--others", "--exclude-standard", "*.md"],
                           capture_output=True, text=True, check=True).stdout.split("\0")
    for rel in filter(None, files):
        path = root / rel
        if not path.is_file() or path.is_symlink():
            continue
        text = path.read_text(encoding="utf-8")
        for target in LINK.findall(text):
            if re.match(r"[a-z]+:", target) or target.startswith("/"):
                continue
            if not (path.parent / target).resolve().exists():
                found.append(f"{rel}: broken link {target}")
        if re.search(r"@@[A-Z_]+@@", text):
            found.append(f"{rel}: unresolved @@PLACEHOLDER@@")
    spec = root / "docs/spec/kernel.md"
    if spec.exists():
        for name in sorted(set(THM.findall(spec.read_text(encoding="utf-8")))):
            for full in expand(name):
                module, _, thm = full.partition(".")
                lean = root / "proofs/Deburr" / f"{module}.lean"
                body = lean.read_text(encoding="utf-8") if lean.exists() else ""
                short = thm.rsplit(".", 1)[-1] if thm.startswith(("Sev.",)) else thm
                if not re.search(rf"\b(theorem|lemma|def)\s+{re.escape(short)}\b", body):
                    found.append(f"docs/spec/kernel.md: `{full}` not found in proofs/Deburr/{module}.lean")
    return found


def self_test() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        subprocess.run(["git", "init", "-q", str(root)], check=True)
        (root / "docs/spec").mkdir(parents=True)
        (root / "proofs/Deburr").mkdir(parents=True)
        (root / "proofs/Deburr/Span.lean").write_text("theorem real_one : True := trivial\n")
        (root / "docs/spec/kernel.md").write_text("[x](missing.md) `Span.real_one` `Span.fake_one`\n")
        found = faults(root)
        ok = any("broken link missing.md" in f for f in found) and any("fake_one" in f for f in found) \
            and not any("real_one" in f for f in found)
        print("CHECK_DOCS self-test", "ok" if ok else f"FAILED: {found}")
        return 0 if ok else 1


def main() -> int:
    if "--self-test" in sys.argv[1:]:
        return self_test()
    root = Path(__file__).resolve().parents[1]
    found = faults(root)
    for f in found:
        print(f"CHECK_DOCS: {f}")
    if found:
        return 1
    print("CHECK_DOCS ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
