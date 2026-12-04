import Deburr.Verdict

/-!
# Exit status (claims EXIT-1 .. EXIT-4)

0: nothing at or above the fail level. 1: findings. 2: could not run (usage, unreadable input,
refused pack, internal error). `couldNot` wins over everything.
-/
namespace Deburr.Exit

open Deburr.Verdict Deburr.Version

def exit (failOn : Sev) (sevs : List Sev) (couldNot : Bool) : Nat :=
  if couldNot then 2 else if sevs.any (fun s => failOn.le s) then 1 else 0

theorem exit_le_two (f : Sev) (l : List Sev) (c : Bool) : exit f l c ≤ 2 := by
  unfold exit; split <;> (try split) <;> omega

/-- EXIT-1: 0 exactly when the run completed and nothing reaches the fail level. -/
theorem exit_zero_iff (f : Sev) (l : List Sev) (c : Bool) :
    exit f l c = 0 ↔ c = false ∧ ∀ s ∈ l, f.le s = false := by
  unfold exit
  cases c <;> simp [List.any_eq_true]

/-- EXIT-2: 2 exactly when the run could not complete. -/
theorem exit_two_iff (f : Sev) (l : List Sev) (c : Bool) : exit f l c = 2 ↔ c = true := by
  unfold exit
  cases c <;> simp <;> split <;> omega

/-- EXIT-3: more findings never lower the status. -/
theorem exit_mono_findings (f : Sev) (l l' : List Sev) (c : Bool) :
    exit f l c ≤ exit f (l ++ l') c := by
  unfold exit
  cases c <;> simp [List.any_append]
  split <;> split <;> simp_all

/-- EXIT-4: a stricter fail level never raises the status. -/
theorem exit_mono_level (f f' : Sev) (hf : f.le f' = true) (l : List Sev) (c : Bool) :
    exit f' l c ≤ exit f l c := by
  unfold exit
  cases c <;> simp
  split <;> split <;> simp_all
  rename_i h1 h2
  obtain ⟨s, hs, hle⟩ := h1
  have := h2 s hs
  have := Sev.le_trans hf hle
  simp_all

/-- Law L3 end to end: with the default fail level (`error`), a finding that a version outside the
verified range lowered to a warning never fails the run. -/
theorem outside_range_never_fails (k : Kind) (st : Standing) (base : Sev)
    (hk : k.weakenable = true) (ho : outside st = true) :
    exit .error [verdict k st base] false = 0 := by
  have := outside_at_most_warning k st base hk ho
  rw [exit_zero_iff]
  refine ⟨rfl, ?_⟩
  intro s hs
  simp at hs; subst hs
  generalize verdict k st base = v at this
  cases v <;> simp_all [Sev.le, Sev.rank]

end Deburr.Exit
