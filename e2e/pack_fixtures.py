#!/usr/bin/env python3
"""Replay pack cases against an already-built deburr. --write captures real reports for review."""

import argparse
import difflib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import tomllib


PACKS = Path(__file__).resolve().parents[1] / "packs"
# Installed paths are inputs to the test, not derived from the matchers under test.
CONFIG = Path("home/.config")
LOCATIONS = {tool: CONFIG / tool for tool in ("atuin", "helix", "herdr", "strop", "tuicr", "tuios")}
LOCATIONS["starship"] = CONFIG
INSTALLED = {
    CONFIG / "starship.toml",
    CONFIG / "atuin/config.toml",
    CONFIG / "helix/config.toml",
    CONFIG / "helix/languages.toml",
    CONFIG / "herdr/config.toml",
    CONFIG / "strop/config.toml",
    CONFIG / "tuicr/config.toml",
    CONFIG / "tuios/config.toml",
}


def case_input(case):
    inputs = [p for p in case.rglob("*") if p.is_file() and p not in (case / "expected.json", case / "tool_version")]
    if len(inputs) != 1:
        raise ValueError("expected exactly one input with its installed basename")
    return inputs[0]


def position(data, offset):
    # Decode only a boundary-checked prefix: RFC columns count Unicode scalars, not bytes.
    prefix = data[:offset].decode("utf-8")
    return (1 + prefix.count("\n"), len(prefix) - prefix.rfind("\n"))


def span(item, data):
    lo, hi = item["start"], item["end"]
    if type(lo) is not int or type(hi) is not int or not 0 <= lo <= hi <= len(data):
        raise ValueError(f"invalid byte span [{lo}, {hi}) in {len(data)} bytes")
    return position(data, lo), position(data, hi)


def capture(binary, tool, case, default_version):
    source = case_input(case)
    path = LOCATIONS[tool] / source.relative_to(case)
    data = source.read_bytes()
    version_file = case / "tool_version"
    version = version_file.read_text(encoding="utf-8").strip() if version_file.exists() else default_version
    with TemporaryDirectory() as work:
        root = Path(work)
        target = root / path
        target.parent.mkdir(parents=True)
        target.write_bytes(data)
        run = subprocess.run(
            [binary, "check", "--layout", "home=home", "--tool-version", f"{tool}={version}",
             "--format", "json", str(path)],
            cwd=root, stdin=subprocess.DEVNULL, capture_output=True, timeout=10,
            env={"HOME": str(root / "home"), "XDG_CONFIG_HOME": str(root / CONFIG),
                 "PATH": "", "CI": "true", "NO_COLOR": "1"},
        )
    if run.returncode not in (0, 1) or run.stderr:
        raise ValueError(f"check exited {run.returncode}: {run.stderr.decode(errors='replace')}")
    if not run.stdout.endswith(b"\n"):
        raise ValueError("incomplete diagnostics frame")
    report = json.loads(run.stdout.decode("utf-8"))
    if report["schema"] != "deburr.diagnostics/v1":
        raise ValueError("not a diagnostics/v1 report")
    # A clean match is not a skip. Don't bless goldens obtained from the wrong layout.
    is_atuin_theme = path.parent == CONFIG / "atuin/themes" and path.suffix == ".toml"
    unmatched = path not in INSTALLED and not is_atuin_theme
    files = report["files"]
    if report["skipped"] != int(unmatched) or len(files) != int(not unmatched):
        raise ValueError(f"wrong selection: {files}, skipped={report['skipped']}")
    if files:
        file = files[0]
        if (file["path"], file["tool"], file["tool_version"], file["version_source"]) != (
            str(path), tool, version, "caller"
        ):
            raise ValueError(f"wrong file or version: {file}")
        if not version_file.exists() and file["standing"] != "verified":
            raise ValueError(f"expected verified coverage: {file}")
    for d in report["diagnostics"]:
        if not files or d["file"] != str(path) or d["standing"] != files[0]["standing"]:
            raise ValueError(f"unexpected diagnostic provenance: {d}")
        coords = ((d["line"], d["column"]), (d["end_line"], d["end_column"]))
        if d["start"] is not None or d["end"] is not None:
            if span(d, data) != coords:
                raise ValueError(f"byte and text locations disagree: {d}")
        elif coords != ((None, None), (None, None)):
            raise ValueError(f"unlocated diagnostic has text location: {d}")
        for label in d["labels"]:
            span(label, data)
        if d["fix"]:
            for edit in d["fix"]["edits"]:
                span(edit, data)
    errors = sum(d["severity"] == "error" for d in report["diagnostics"])
    if run.returncode != int(errors > 0) or report["summary"]["errors"] != errors:
        raise ValueError("exit status or summary disagrees with diagnostics")
    return report


def canonical(report):
    return json.dumps(report, ensure_ascii=False, sort_keys=True, indent=2) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="candidate deburr executable")
    parser.add_argument("--pack", choices=sorted(LOCATIONS), action="append", help="restrict to this pack (repeatable)")
    parser.add_argument("--write", action="store_true", help="regenerate selected expected.json; review every diff")
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    updates = []
    tested = 0
    failed = False
    for tool in args.pack or sorted(LOCATIONS):
        base = PACKS / tool
        version = tomllib.loads((base / "pack.toml").read_text(encoding="utf-8"))["coverage"]["verified"][0]
        cases = sorted(p for p in (base / "fixtures").iterdir() if p.is_dir())
        if not cases:
            raise ValueError(f"no fixtures for {tool}")
        for case in cases:
            tested += 1
            golden = case / "expected.json"
            try:
                actual = canonical(capture(binary, tool, case, version))
                if args.write:
                    updates.append((golden, actual))
                else:
                    expected = canonical(json.loads(golden.read_text(encoding="utf-8")))
                    if actual != expected:
                        diff = difflib.unified_diff(expected.splitlines(True), actual.splitlines(True),
                                                    fromfile="expected", tofile="candidate")
                        raise ValueError("report mismatch\n" + "".join(diff))
            except (KeyError, ValueError, OSError, subprocess.TimeoutExpired) as exc:
                print(f"{tool}/{case.name}: {exc}", file=sys.stderr)
                failed = True
    if failed:
        return 1
    for golden, actual in updates:
        golden.write_text(actual, encoding="utf-8")
    print(f"{'Captured' if args.write else 'Matched'} {tested} pack fixtures.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
