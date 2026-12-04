/-!
# Tool versions (claims VER-1 .. VER-5)

A version is a non-empty list of numeric components (`v25.7`, `25.07`, `1.2.3`). Order compares
components left to right and treats missing trailing components as zero, so `25.7 = 25.7.0`.
Anything else (pre-release suffixes, words) is not a version: `parse` is `none`, and the verdict
treats the tool version as unknown instead of guessing.
-/
namespace Deburr.Version

abbrev Version := List Nat

/-- `a ≤ b`, missing trailing components being zero. -/
def vle : Version → Version → Bool
  | [], _ => true
  | x :: xs, [] => x == 0 && vle xs []
  | x :: xs, y :: ys => x < y || (x == y && vle xs ys)

def veq (a b : Version) : Bool := vle a b && vle b a

theorem vle_nil_right : ∀ a : Version, vle a [] = true ↔ ∀ x ∈ a, x = 0 := by
  intro a
  induction a with
  | nil => simp [vle]
  | cons x xs ih => simp [vle, ih]

/-- VER-1a: reflexive. -/
theorem vle_refl : ∀ a : Version, vle a a = true := by
  intro a; induction a with
  | nil => rfl
  | cons x xs ih => simp [vle, ih]

/-- VER-1b: total. -/
theorem vle_total : ∀ a b : Version, vle a b = true ∨ vle b a = true := by
  intro a
  induction a with
  | nil => intro b; simp [vle]
  | cons x xs ih =>
    intro b
    cases b with
    | nil => simp [vle]
    | cons y ys =>
      have := ih ys
      simp only [vle, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq]
      grind

/-- VER-1c: transitive. -/
theorem vle_trans : ∀ a b c : Version, vle a b = true → vle b c = true → vle a c = true := by
  intro a
  induction a with
  | nil => intros; rfl
  | cons x xs ih =>
    intro b c hab hbc
    cases b with
    | nil =>
      simp only [vle, Bool.and_eq_true, beq_iff_eq] at hab
      obtain ⟨hx, hxs⟩ := hab
      cases c with
      | nil => simp [vle, hx, hxs]
      | cons z zs =>
        have hxs' : ∀ y ∈ xs, y = 0 := (vle_nil_right xs).1 hxs
        -- x = 0 and the rest of `xs` is all zero: `xs ≤ zs` because every `y = 0 ≤` anything
        have key : ∀ (l : Version) (r : Version), (∀ y ∈ l, y = 0) → vle l r = true := by
          intro l; induction l with
          | nil => intros; rfl
          | cons p ps ihp =>
            intro r hz
            cases r with
            | nil => simp [vle, hz p (by simp), (vle_nil_right ps).2 (fun y hy => hz y (by simp [hy]))]
            | cons q qs =>
              have hp := hz p (by simp)
              have := ihp qs (fun y hy => hz y (by simp [hy]))
              simp only [vle, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq]
              grind
        simp only [vle, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq]
        have := key xs zs hxs'
        grind
    | cons y ys =>
      cases c with
      | nil =>
        simp only [vle, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq] at hab hbc
        obtain ⟨hy, hys⟩ := hbc
        simp only [vle, Bool.and_eq_true, beq_iff_eq]
        rcases hab with h | ⟨h, h'⟩
        · omega
        · have := ih ys [] h' (by simpa using hys)
          exact ⟨by omega, by simpa using this⟩
      | cons z zs =>
        simp only [vle, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq] at hab hbc ⊢
        rcases hab with h1 | ⟨h1, h1'⟩ <;> rcases hbc with h2 | ⟨h2, h2'⟩
        · omega
        · omega
        · omega
        · right
          exact ⟨by omega, ih ys zs h1' h2'⟩

theorem veq_refl (a : Version) : veq a a = true := by simp [veq, vle_refl]

theorem veq_comm (a b : Version) : veq a b = veq b a := by
  simp [veq, Bool.and_comm]

/-- VER-3: appending zero components does not change a version. -/
theorem vle_append_zero_right : ∀ a : Version, vle a (a ++ [0]) = true := by
  intro a; induction a with
  | nil => rfl
  | cons x xs ih => simp [vle, ih]

theorem vle_append_zero_left : ∀ a : Version, vle (a ++ [0]) a = true := by
  intro a; induction a with
  | nil => simp [vle]
  | cons x xs ih => simp [vle, ih]

theorem append_zero (a : Version) : veq a (a ++ [0]) = true := by
  simp [veq, vle_append_zero_right, vle_append_zero_left]

/-! ## Parsing -/

def isDigit (b : Nat) : Bool := 48 ≤ b && b ≤ 57

def segValue (seg : List Nat) : Nat := seg.foldl (fun acc d => acc * 10 + (d - 48)) 0

/-- A numeric component: non-empty, digits only, below 2^64 (the Rust kernel uses `u64`). -/
def parseSeg (seg : List Nat) : Option Nat :=
  if seg.isEmpty then none
  else if seg.all isDigit then
    (if segValue seg < 18446744073709551616 then some (segValue seg) else none)
  else none

def splitDots : List Nat → List Nat → List (List Nat)
  | [], cur => [cur.reverse]
  | b :: t, cur => if b = 46 then cur.reverse :: splitDots t [] else splitDots t (b :: cur)

/-- Drop one leading `v` or `V`. -/
def stripV : List Nat → List Nat
  | b :: t => if b = 118 ∨ b = 86 then t else b :: t
  | [] => []

def parseCore (l : List Nat) : Option Version := (splitDots l []).mapM parseSeg

def parse (l : List Nat) : Option Version := parseCore (stripV l)

/-- VER-2: a `v` prefix does not change the version (`v25.7` is `25.7`). -/
theorem parse_v_prefix (s : List Nat) (h : s.head? ≠ some 118 ∧ s.head? ≠ some 86) :
    parse (118 :: s) = parse s := by
  unfold parse stripV
  cases s with
  | nil => simp
  | cons c t => simp at h; simp [h.1, h.2]

/-- The old W10 bug as theorems: `v25.7`, `25.7`, `25.07` and `25.7.0` are the same version. -/
theorem w10_regression :
    (parse [118, 50, 53, 46, 55] = some [25, 7]) ∧
    (parse [50, 53, 46, 48, 55] = some [25, 7]) ∧
    (veq [25, 7] [25, 7, 0] = true) ∧
    (parse [50, 53, 46, 55, 45, 114, 99] = none) := by
  decide

/-! ## Ranges and standing -/

inductive Standing where
  | verified | newer | older | assumed
  deriving DecidableEq, Repr

/-- Where a (possibly unknown) tool version stands against a pack's verified range `[lo, hi]`. -/
def standing (v : Option Version) (lo hi : Version) : Standing :=
  match v with
  | none => .assumed
  | some v => if vle lo v && vle v hi then .verified else if vle v hi then .older else .newer

def inRange (v lo hi : Version) : Bool := vle lo v && vle v hi

/-- VER-4: the standing is `verified` iff the version is in the range; `newer` iff above `hi`;
`older` iff below `lo` (and not above `hi`). -/
theorem standing_verified_iff (v lo hi : Version) :
    standing (some v) lo hi = .verified ↔ inRange v lo hi = true := by
  unfold standing inRange
  cases h1 : vle lo v <;> cases h2 : vle v hi <;> simp [h1, h2]

theorem standing_newer_iff (v lo hi : Version) :
    standing (some v) lo hi = .newer ↔ vle v hi = false := by
  unfold standing
  cases h1 : vle v hi <;> cases h2 : vle lo v <;> simp [h1, h2]

theorem standing_older_iff (v lo hi : Version) :
    standing (some v) lo hi = .older ↔ vle v hi = true ∧ vle lo v = false := by
  unfold standing
  cases h1 : vle v hi <;> cases h2 : vle lo v <;> simp [h1, h2]

theorem standing_none (lo hi : Version) : standing none lo hi = .assumed := rfl

/-- VER-5: monotonicity. A version above `hi` stays above `hi` when it grows; one below `lo`
stays below when it shrinks. -/
theorem newer_mono {v v' : Version} (lo hi : Version) (h : vle v v' = true)
    (hn : standing (some v) lo hi = .newer) : standing (some v') lo hi = .newer := by
  rw [standing_newer_iff] at *
  cases h' : vle v' hi
  · rfl
  · have := vle_trans _ _ _ h h'
    simp_all

theorem older_mono {v v' : Version} (lo hi : Version) (h : vle v v' = true)
    (hn : standing (some v') lo hi = .older) : standing (some v) lo hi = .older := by
  rw [standing_older_iff] at *
  obtain ⟨h1, h2⟩ := hn
  refine ⟨vle_trans _ _ _ h h1, ?_⟩
  cases h3 : vle lo v
  · rfl
  · have := vle_trans _ _ _ h3 h
    simp_all

/-- A key introduced in `since` is not available in `v`. -/
def sinceUnmet (v since : Version) : Bool := !(vle since v)
/-- A key removed in `rem` is gone in `v`. -/
def removedBy (v rem : Version) : Bool := vle rem v

theorem sinceUnmet_anti {v v' : Version} (since : Version) (h : vle v v' = true)
    (hu : sinceUnmet v' since = true) : sinceUnmet v since = true := by
  simp only [sinceUnmet, Bool.not_eq_true'] at *
  cases h2 : vle since v
  · rfl
  · have := vle_trans _ _ _ h2 h
    simp_all

theorem removedBy_mono {v v' : Version} (rem : Version) (h : vle v v' = true)
    (hu : removedBy v rem = true) : removedBy v' rem = true := by
  simp only [removedBy] at *
  exact vle_trans _ _ _ hu h

end Deburr.Version
