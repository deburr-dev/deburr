import Deburr

/-!
# Conformance vectors

`lake exe vectors` evaluates the Lean definitions of every kernel function on a fixed, mostly
exhaustive input set and prints one line per case: `<op> <args> => <result>`. The output is
committed as `vectors/kernel.txt`; the gate regenerates it and refuses drift, and
`crates/deburr-kernel/tests/lean_vectors.rs` replays every line against the Rust kernel. This is
the tie between the proved definitions and the Rust code (docs/design/02-architecture.md §3).
-/
open Deburr Deburr.Position Deburr.Span Deburr.Version Deburr.Verdict Deburr.Exit Deburr.Order Deburr.Admit

def csv (l : List Nat) : String := if l.isEmpty then "-" else ",".intercalate (l.map toString)

def unitW : String → (Nat → Nat)
  | "bytes" => byteW | "scalars" => scalarW | _ => utf16W

def tokens : List (List Nat) := [[97], [10], [195, 169], [240, 159, 152, 128]]

def texts : Nat → List (List Nat)
  | 0 => [[]]
  | n + 1 => [] :: (texts n).flatMap fun t => tokens.map fun k => t ++ k

def texts3 : List (List Nat) :=
  ((texts 3).eraseDups) ++ [[128], [255, 10, 128], [10, 10], [97, 10, 10, 97]]

def posLines : List String := Id.run do
  let mut out := []
  for t in texts3 do
    for off in List.range (t.length + 2) do
      for u in ["bytes", "scalars", "utf16"] do
        let p := scan (unitW u) t off
        out := out ++ [s!"pos {u} {csv t} {off} => {p.1} {p.2}"]
    for l in List.range 4 do
      for c in List.range 3 do
        out := out ++ [s!"offset {csv t} {l} {c} => {toOffset t (l, c)}"]
  return out

def spans : List Span := Id.run do
  let mut out := []
  for a in List.range 4 do
    for b in List.range 4 do
      if a ≤ b then out := out ++ [⟨a, b⟩]
  return out

def spanLines : List String := Id.run do
  let mut out := []
  for x in spans do
    for y in spans do
      let h := hull x y
      out := out ++ [s!"hull {x.start} {x.stop} {y.start} {y.stop} => {h.start} {h.stop}"]
      out := out ++ [s!"contains {x.start} {x.stop} {y.start} {y.stop} => {if decide (contains x y) then 1 else 0}"]
  return out

def vstrs : List String :=
  ["25.7", "v25.7", "25.07", "25.7.0", "V1.2.3", "1.2.3-rc1", "_", "v", "1..2", "1.", "abc",
   "18446744073709551615", "18446744073709551616", "0", "00.0", "vv1", "1.2.3.4.5", "24.3",
   "25.1.1", "1.10", "1.9", "0.0.0.1", "-1"]

def bytesOf (s : String) : List Nat := if s == "_" then [] else s.toUTF8.toList.map (·.toNat)
def showV : Option Version → String
  | none => "none" | some v => csv v
def b2 (b : Bool) : String := if b then "1" else "0"

def versionLines : List String := Id.run do
  let mut out := []
  for s in vstrs do
    out := out ++ [s!"parse {s} => {showV (parse (bytesOf s))}"]
  for s in vstrs do
    for t in vstrs do
      match parse (bytesOf s), parse (bytesOf t) with
      | some a, some b =>
        out := out ++ [s!"vle {s} {t} => {b2 (vle a b)}"]
        out := out ++ [s!"since_unmet {s} {t} => {b2 (sinceUnmet a b)}"]
        out := out ++ [s!"removed_by {s} {t} => {b2 (removedBy a b)}"]
      | _, _ => pure ()
  let ranges := [("24.3", "25.7"), ("1.0", "1.0"), ("0", "25.7.0")]
  for s in "?" :: vstrs do
    for (lo, hi) in ranges do
      let v := if s == "?" then none else parse (bytesOf s)
      match (if s == "?" then some none else v.map some), parse (bytesOf lo), parse (bytesOf hi) with
      | some vv, some l, some h =>
        let st := standing vv l h
        let name := match st with | .verified => "verified" | .newer => "newer" | .older => "older" | .assumed => "assumed"
        out := out ++ [s!"standing {s} {lo} {hi} => {name}"]
      | _, _, _ => pure ()
  return out

def kinds : List (String × Kind) :=
  [("unknown_key", .unknownKey), ("unknown_section", .unknownSection), ("wrong_type", .wrongType),
   ("bad_value", .badValue), ("needs_newer", .needsNewer), ("removed", .removed),
   ("deprecated", .deprecated), ("syntax", .syntax), ("duplicate_key", .duplicateKey)]
def standings : List (String × Standing) :=
  [("verified", .verified), ("newer", .newer), ("older", .older), ("assumed", .assumed)]
def sevs : List (String × Sev) := [("info", .info), ("warning", .warning), ("error", .error)]
def sevName : Sev → String | .info => "info" | .warning => "warning" | .error => "error"
def showSev : Option Sev → String | none => "none" | some s => sevName s
def levels : List (String × Option Level) :=
  [("-", none), ("off", some .off), ("info", some (.at .info)), ("warning", some (.at .warning)),
   ("error", some (.at .error))]

def verdictLines : List String := Id.run do
  let mut out := []
  for (kn, k) in kinds do
    for (sn, st) in standings do
      for (bn, b) in sevs do
        out := out ++ [s!"verdict {kn} {sn} {bn} => {sevName (verdict k st b)}"]
        out := out ++ [s!"judge 1 {kn} {sn} {bn} => {showSev (judge true k st b)}"]
        out := out ++ [s!"judge 0 {kn} {sn} {bn} => {showSev (judge false k st b)}"]
  for syn in [true, false] do
    for (pn, p) in sevs do
      for (an, a) in levels do
        for (bn, b) in levels do
          for (cn, c) in levels do
            out := out ++ [s!"resolve {b2 syn} {pn} {an} {bn} {cn} => {showSev (resolve syn p a b c)}"]
  return out

def sevLists : Nat → List (List (String × Sev))
  | 0 => [[]]
  | n + 1 => [] :: (sevLists n).flatMap fun l => sevs.map fun s => l ++ [s]

def exitLines : List String := Id.run do
  let mut out := []
  for (fn, f) in sevs do
    for l in (sevLists 3).eraseDups do
      for c in [false, true] do
        let names := if l.isEmpty then "-" else ",".intercalate (l.map (·.1))
        out := out ++ [s!"exit {fn} {names} {b2 c} => {exit f (l.map (·.2)) c}"]
  return out

def supOpts : List Supp := [⟨1, ⟨0, 5⟩⟩, ⟨1, ⟨2, 3⟩⟩, ⟨2, ⟨0, 5⟩⟩, ⟨2, ⟨2, 3⟩⟩]
def hitOpts : List Hit := [⟨1, ⟨2, 3⟩⟩, ⟨1, ⟨0, 1⟩⟩, ⟨2, ⟨2, 3⟩⟩, ⟨2, ⟨0, 5⟩⟩]
def lists2 {α : Type} (o : List α) : List (List α) :=
  [[]] ++ o.map (fun x => [x]) ++ o.flatMap (fun x => o.map (fun y => [x, y]))
def showSup (s : Supp) : String := s!"{s.code}:{s.target.start}:{s.target.stop}"
def showHit (h : Hit) : String := s!"{h.code}:{h.span.start}:{h.span.stop}"
def csvS {α : Type} (f : α → String) (l : List α) : String :=
  if l.isEmpty then "-" else ",".intercalate (l.map f)

def suppressLines : List String := Id.run do
  let mut out := []
  for sups in lists2 supOpts do
    for hits in lists2 hitOpts do
      let idx := (List.range sups.length).filter fun i =>
        match sups[i]? with
        | some s => decide (s ∈ unused sups hits) && !(hits.any fun h => s.covers h)
        | none => false
      out := out ++ [s!"unused {csvS showSup sups} {csvS showHit hits} => {csv idx}"]
  for sups in lists2 supOpts do
    for h in hitOpts do
      out := out ++ [s!"suppressed {csvS showSup sups} {showHit h} => {b2 (suppressed sups h)}"]
  return out

def lcg (s : Nat) : Nat := (s * 1103515245 + 12345) % 2147483648

def keyLists : List (List Key) := Id.run do
  let mut seed := 7
  let mut out := []
  for n in List.range 70 do
    let len := n % 7
    let mut l := []
    for _ in List.range len do
      let mut f := []
      for _ in List.range 5 do
        seed := lcg seed
        f := f ++ [(seed / 65536) % 3]
      match f with
      | [a, b, c, d, e] => l := l ++ [Key.mk a b c d e]
      | _ => pure ()
    out := out ++ [l]
  return out

def showKey (k : Key) : String := s!"{k.file}.{k.start}.{k.stop}.{k.code}.{k.msg}"

def orderLines : List String :=
  keyLists.map fun l => s!"sort {csvS showKey l} => {csvS showKey (sortKeys l)}"

def showVerdict : Admit.Verdict → String
  | .admittedByPin => "admitted-by-pin" | .admittedByApproval => "admitted-by-approval"
  | .refusedFormat => "refused-format" | .refusedEngine => "refused-engine"
  | .refusedPinMismatch => "refused-pin-mismatch" | .needsApproval => "needs-approval"

def showPair (p : Nat × Nat) : String := s!"{p.1}:{p.2}"

def admitLines : List String := Id.run do
  let mut out := []
  let pinSets : List (List (Nat × Nat)) := [[], [(1, 1)], [(2, 2)], [(1, 1), (2, 2)]]
  let apprSets : List (List (Nat × Nat)) :=
    [[], [(1, 1)], [(1, 2)], [(2, 2)], [(1, 1), (2, 2)], [(1, 2), (2, 2)], [(1, 1), (1, 2)], [(1, 1), (1, 2), (2, 2)]]
  for pins in pinSets do
    for ap in apprSets do
      for id in [1, 2] do
        for d in [1, 2] do
          for f in [true, false] do
            for e in [true, false] do
              let c : Candidate := ⟨id, d, 0, f, e⟩
              out := out ++ [s!"admit {csvS showPair pins} {csvS showPair ap} {id} {d} {b2 f} {b2 e} => {showVerdict (admit ⟨pins, ap⟩ c)}"]
  return out

def admOpts : List Admitted :=
  [false, true].flatMap fun l => [1, 2].flatMap fun r => [1, 2].map fun d => ⟨l, r, d⟩

def showAdm (a : Admitted) : String := s!"{b2 a.isLocal}.{a.revision}.{a.digest}"

def selectLines : List String := Id.run do
  let mut out := []
  let all := [[]] ++ admOpts.map (fun x => [x]) ++ admOpts.flatMap (fun x => admOpts.map (fun y => [x, y])) ++
    admOpts.flatMap (fun x => admOpts.flatMap (fun y => admOpts.map (fun z => [x, y, z])))
  for l in all do
    out := out ++ [s!"select {csvS showAdm l} => {match select l with | none => "none" | some a => showAdm a}"]
  return out

-- "_" encodes an empty key and "-" an empty candidate list; neither is a test key.
def suggestLines : List String := Id.run do
  let mut out := []
  let cases := ["_", "a", "b", "aa", "ab", "ba", "bb", "aab", "aba", "baa", "é", "é"]
  for a in cases do
    for b in cases do
      for limit in [0, 1, 2, 3, 18446744073709551615] do
        let d := Suggest.boundedDistance (bytesOf a) (bytesOf b) limit
        out := s!"distance {a} {b} {limit} => {d.elim "none" toString}" :: out
  -- A shift needs *both* an insertion and a deletion: substitutions alone cost six.
  for (a, b) in [("abcabc", "bcabca"), ("bcabca", "abcabc")] do
    for limit in [1, 2] do
      let d := Suggest.boundedDistance (bytesOf a) (bytesOf b) limit
      out := s!"distance {a} {b} {limit} => {d.elim "none" toString}" :: out
  for a in ["_", "a", "ab", "scrollof", "josé"] do
    let sets := lists2 ["_", "a", "b", "aa"] ++
      [["scrolloff", "scroll", "scrollof"], ["scroll", "scrolloff"], ["jose", "josè", "josh"]]
    for cs in sets do
      for limit in [0, 1, 2] do
        let best := Suggest.suggest (bytesOf a) limit (cs.map bytesOf)
        let answer := best.bind fun k => cs.find? fun c => bytesOf c == k
        out := s!"suggest {a} {csvS id cs} {limit} => {answer.getD "none"}" :: out
  return out.reverse

def main : IO Unit := do
  IO.println "# Generated by `lake exe vectors` from proofs/Deburr/*.lean. Do not edit."
  IO.println "# Format: <op> <args> => <result>. Replayed by crates/deburr-kernel/tests/lean_vectors.rs."
  for l in posLines ++ spanLines ++ versionLines ++ verdictLines ++ exitLines ++ suppressLines ++ orderLines ++ admitLines ++ selectLines ++ suggestLines do
    IO.println l
