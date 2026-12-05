#!/usr/bin/env python3
"""Calibrate the Rust-vs-Lean differential test: each source mutant of the kernel must make
crates/deburr-kernel/tests/lean_vectors.rs fail. A surviving mutant means the vectors do not
pin that behaviour (add vectors to proofs/Vectors.lean). The tree is restored afterwards.

Usage: python3 scripts/kernel_mutants.py            run every mutant
"""
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
K = "crates/deburr-kernel/src/"

# (name, file, before, after): `before` must occur exactly once.
MUTANTS = [
    ("pos-line-strict", "position.rs", "Some(start) if *start <= offset => lo = mid", "Some(start) if *start < offset => lo = mid"),
    ("pos-utf16-lead-one", "position.rs", "} else if byte >= 0xF0 {\n                2", "} else if byte >= 0xF0 {\n                1"),
    ("pos-scalar-counts-continuation", "position.rs", "ColumnUnit::Scalars => {\n            if continuation {\n                0", "ColumnUnit::Scalars => {\n            if continuation {\n                1"),
    ("pos-offset-past-end", "position.rs", "None => text_len,", "None => 0,"),
    ("span-hull-first", "span.rs", "let end = if self.end >= other.end {", "let end = if self.end <= other.end {"),
    ("span-contains-strict", "span.rs", "self.start <= inner.start && inner.end <= self.end", "self.start < inner.start && inner.end <= self.end"),
    ("ver-prefix-case", "version.rs", "Some((b'v' | b'V', rest))", "Some((b'v', rest))"),
    ("ver-no-zero-pad", "version.rs", "let y = other.0.get(i).copied().unwrap_or(0);", "let y = other.0.get(i).copied().unwrap_or(u64::MAX);"),
    ("ver-le-flipped", "version.rs", "if x < y {\n                return true;", "if x > y {\n                return true;"),
    ("ver-standing-swap", "version.rs", "Standing::Older\n            } else {\n                Standing::Newer", "Standing::Newer\n            } else {\n                Standing::Older"),
    ("ver-removed-strict", "version.rs", "removed.le(self)\n", "!self.le(removed)\n"),
    ("vrd-no-weakening", "verdict.rs", "base.min(Sev::Warning)", "base"),
    ("vrd-weaken-removed", "verdict.rs", "Self::UnknownKey | Self::UnknownSection | Self::WrongType | Self::BadValue => true,\n            Self::NeedsNewer\n            | Self::Removed\n", "Self::UnknownKey | Self::UnknownSection | Self::WrongType | Self::BadValue | Self::Removed => true,\n            Self::NeedsNewer\n"),
    ("vrd-judge-free", "verdict.rs", "if free {\n        None", "if !free {\n        None"),
    ("sev-cli-vs-inline", "verdict.rs", "(Some(level), _, _) | (None, Some(level), _)", "(_, Some(level), _) | (Some(level), None, _)"),
    ("sev-syntax-suppressible", "verdict.rs", "if is_syntax {\n        return Some(pack);", "if false {\n        return Some(pack);"),
    ("sev-unused-inverted", "verdict.rs", "if !used {\n            out.push(i);", "if used {\n            out.push(i);"),
    ("exit-could-not-run", "exit.rs", "return 2;", "return 1;"),
    ("exit-level-strict", "exit.rs", "*sev >= fail_on", "*sev > fail_on"),
    ("ord-reversed", "order.rs", "Some(prev) if *prev > key => at = before", "Some(prev) if *prev < key => at = before"),
    ("adm-approval-beats-pin", "admit.rs", "} else if has_pin(trust, &candidate.id) {\n        Verdict::RefusedPinMismatch", "} else if has_pin(trust, &candidate.id) && false {\n        Verdict::RefusedPinMismatch"),
    ("adm-engine-ignored", "admit.rs", "} else if !candidate.engine_ok {\n        Verdict::RefusedEngine", "} else if false {\n        Verdict::RefusedEngine"),
    ("sel-revision-only", "admit.rs", "Some(b) if b >= *c => Some(b),", "Some(b) if b.revision >= c.revision => Some(b),"),
    ("sel-local-ignored", "admit.rs", "pub struct Admitted {\n    /// User-supplied (not embedded).\n    pub is_local: bool,\n    /// Pack revision.\n    pub revision: u32,", "pub struct Admitted {\n    /// Pack revision.\n    pub revision: u32,\n    /// User-supplied (not embedded).\n    pub is_local: bool,"),
    ("sug-exclusive-limit", "suggest.rs", "(cost <= limit).then_some(cost)", "(cost < limit).then_some(cost)"),
    ("sug-discount-diagonal", "suggest.rs", "let diagonal = prev.cost(before, outside);", "let diagonal = prev.cost(before, outside).saturating_sub(1);"),
    ("sug-no-insertion", "suggest.rs", "left.min(prev.cost(j, outside))", "prev.cost(j, outside)"),
    ("sug-reverse-tie", "suggest.rs", "Some(candidate) < best", "Some(candidate) > best"),
]


def main() -> int:
    survivors = []
    for name, file, before, after in MUTANTS:
        path = ROOT / K / file
        original = path.read_text()
        if original.count(before) != 1:
            print(f"BAD MUTANT {name}: `before` occurs {original.count(before)} times in {file}")
            return 2
        try:
            path.write_text(original.replace(before, after))
            result = subprocess.run(
                ["cargo", "test", "-q", "-p", "deburr-kernel", "--test", "lean_vectors"],
                cwd=ROOT, capture_output=True, text=True)
        finally:
            path.write_text(original)
        output = result.stdout + result.stderr
        killed = result.returncode != 0 and "test result: FAILED" in output
        print(f"{'killed  ' if killed else 'SURVIVED'} {name}")
        if not killed:
            survivors.append(name)
    if survivors:
        print(f"{len(survivors)} mutant(s) survived: {', '.join(survivors)}")
        return 1
    print(f"all {len(MUTANTS)} mutants killed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
