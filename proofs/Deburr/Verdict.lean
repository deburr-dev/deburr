import Deburr.Version
import Deburr.Span

/-!
# Verdict, severity layers, suppression (claims VRD-*, SEV-*)

`verdict` is the table of docs/design/01 §7. Its law (L3): a version outside the verified range,
or an unknown version, can only lower a finding's severity, never raise it.
`resolve` is the final severity after project config, inline directives and CLI flags.
-/
namespace Deburr.Verdict

open Deburr.Version Deburr.Span

inductive Sev where
  | info | warning | error
  deriving DecidableEq, Repr

def Sev.rank : Sev → Nat
  | .info => 0 | .warning => 1 | .error => 2

def Sev.le (a b : Sev) : Bool := a.rank ≤ b.rank
def Sev.min (a b : Sev) : Sev := if a.rank ≤ b.rank then a else b

theorem Sev.le_refl (a : Sev) : a.le a = true := by cases a <;> rfl
theorem Sev.le_trans {a b c : Sev} : a.le b = true → b.le c = true → a.le c = true := by
  cases a <;> cases b <;> cases c <;> simp [Sev.le, Sev.rank]
theorem Sev.le_antisymm {a b : Sev} : a.le b = true → b.le a = true → a = b := by
  cases a <;> cases b <;> simp [Sev.le, Sev.rank]
theorem Sev.le_total (a b : Sev) : a.le b = true ∨ b.le a = true := by
  cases a <;> cases b <;> simp [Sev.le, Sev.rank]
theorem Sev.min_le_left (a b : Sev) : (a.min b).le a = true := by
  cases a <;> cases b <;> simp [Sev.min, Sev.le, Sev.rank]

inductive Kind where
  | unknownKey | unknownSection | wrongType | badValue   -- depend on the pack table being complete
  | needsNewer | removed | deprecated                    -- depend on the pack's per-key version data
  | syntax | duplicateKey                                -- do not depend on any pack
  deriving DecidableEq, Repr

/-- Findings whose truth depends on the pack covering the tool version in use. -/
def Kind.weakenable : Kind → Bool
  | .unknownKey | .unknownSection | .wrongType | .badValue => true
  | _ => false

def outside : Standing → Bool
  | .newer | .older => true
  | _ => false

/-- The severity of a finding of `kind` whose pack default is `base`, for a version standing. -/
def verdict (k : Kind) (st : Standing) (base : Sev) : Sev :=
  if k.weakenable && outside st then base.min .warning else base

/-- A free node yields no finding; any other node yields the verdict. -/
def judge (free : Bool) (k : Kind) (st : Standing) (base : Sev) : Option Sev :=
  if free then none else some (verdict k st base)

/-- VRD-1: nothing is reported under a `free` node. -/
theorem judge_free (k : Kind) (st : Standing) (base : Sev) : judge true k st base = none := rfl

/-- VRD-2: outside the verified range, table-dependent findings are at most warnings. -/
theorem outside_at_most_warning (k : Kind) (st : Standing) (base : Sev)
    (hk : k.weakenable = true) (ho : outside st = true) : (verdict k st base).le .warning = true := by
  simp only [verdict, hk, ho, Bool.and_self, ite_true]
  cases base <;> simp [Sev.min, Sev.le, Sev.rank]

/-- VRD-3 (law L3): no standing raises severity above the pack's own (in-range) verdict. -/
theorem verdict_never_raises (k : Kind) (st : Standing) (base : Sev) :
    (verdict k st base).le base = true := by
  cases k <;> cases st <;> cases base <;> decide

/-- In-range verdicts are the pack's own severity. -/
theorem verdict_verified (k : Kind) (base : Sev) : verdict k .verified base = base := by
  simp [verdict, outside]

/-- An unknown version is checked as the newest verified one: same severity, never higher. -/
theorem verdict_assumed (k : Kind) (base : Sev) : verdict k .assumed base = base := by
  simp [verdict, outside]

/-- VRD-4: syntax and duplicate-key findings do not depend on the version standing. -/
theorem verdict_syntax (st : Standing) (base : Sev) : verdict .syntax st base = base := by
  simp [verdict, Kind.weakenable]

/-! ## Severity layers -/

inductive Level where
  | off
  | at (s : Sev)
  deriving DecidableEq, Repr

def Level.apply : Level → Option Sev
  | .off => none
  | .at s => some s

/-- Final severity, `none` meaning suppressed. Precedence: CLI > inline > project > pack default.
A syntax finding is never changed or suppressed by any layer. -/
def resolve (isSyntax : Bool) (pack : Sev) (project inline cli : Option Level) : Option Sev :=
  if isSyntax then some pack
  else match cli, inline, project with
    | some l, _, _ => l.apply
    | none, some l, _ => l.apply
    | none, none, some l => l.apply
    | none, none, none => some pack

/-- SEV-1: precedence. -/
theorem resolve_cli (pack : Sev) (project inline : Option Level) (l : Level) :
    resolve false pack project inline (some l) = l.apply := rfl

theorem resolve_inline (pack : Sev) (project : Option Level) (l : Level) (cli : Option Level)
    (hc : cli = none) : resolve false pack project (some l) cli = l.apply := by
  subst hc; rfl

theorem resolve_project (pack : Sev) (l : Level) :
    resolve false pack (some l) none none = l.apply := rfl

theorem resolve_default (pack : Sev) : resolve false pack none none none = some pack := rfl

/-- SEV-2: no layer touches a syntax finding. -/
theorem resolve_syntax (pack : Sev) (project inline cli : Option Level) :
    resolve true pack project inline cli = some pack := rfl

/-! ## Suppression -/

structure Supp where
  code : Nat
  target : Span
  deriving DecidableEq, Repr

structure Hit where
  code : Nat
  span : Span
  deriving DecidableEq, Repr

def Supp.covers (s : Supp) (h : Hit) : Bool := s.code == h.code && decide (contains s.target h.span)

def suppressed (sups : List Supp) (h : Hit) : Bool := sups.any (fun s => s.covers h)

/-- Suppressions that matched no finding; each is reported as `DBR-P003`. -/
def unused (sups : List Supp) (hits : List Hit) : List Supp :=
  sups.filter (fun s => !(hits.any (fun h => s.covers h)))

/-- SEV-3: a suppression is reported exactly when no finding it covers exists. -/
theorem mem_unused (sups : List Supp) (hits : List Hit) (s : Supp) :
    s ∈ unused sups hits ↔ s ∈ sups ∧ ∀ h ∈ hits, s.covers h = false := by
  simp only [unused, List.mem_filter, Bool.not_eq_true', Bool.eq_false_iff]
  grind

/-- A finding covered by a suppression marks it used. -/
theorem covered_is_used (sups : List Supp) (hits : List Hit) (s : Supp) (h : Hit)
    (hs : s ∈ sups) (hh : h ∈ hits) (hc : s.covers h = true) : s ∉ unused sups hits := by
  rw [mem_unused]; intro ⟨_, H⟩; simp [H h hh] at hc

end Deburr.Verdict
