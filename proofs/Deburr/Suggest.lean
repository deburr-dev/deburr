import Std

/-! Kernel #15: unit-cost Levenshtein distance and thresholded nearest key. Keys are sequences
of UTF-8 bytes, modelled as naturals. The definitions also work on arbitrary natural sequences. -/
namespace Deburr.Suggest

abbrev Key := List Nat

/-- Insert, delete and substitute cost one; matching heads cost nothing. -/
def distance : Key → Key → Nat
  | [], ys => ys.length
  | x :: xs, [] => xs.length + 1
  | x :: xs, y :: ys =>
    if x = y then distance xs ys else
      1 + min (distance xs (y :: ys)) (min (distance (x :: xs) ys) (distance xs ys))
termination_by xs ys => xs.length + ys.length

/-- SUG-2: no distinct key is an exact match. -/
theorem distance_zero_iff (a b : Key) : distance a b = 0 ↔ a = b := by
  induction a generalizing b with
  | nil => simp [distance]
  | cons x xs ih =>
    cases b with
    | nil => simp [distance]
    | cons y ys => by_cases h : x = y <;> simp [distance, h, ih]

def boundedDistance (a b : Key) (limit : Nat) : Option Nat :=
  let d := distance a b
  if d ≤ limit then some d else none

theorem bounded_iff (a b : Key) (limit d : Nat) :
    boundedDistance a b limit = some d ↔ d = distance a b ∧ d ≤ limit := by
  by_cases h : distance a b ≤ limit <;> simp [boundedDistance, h] <;> omega

-- Lexicographic order on [distance, byte₀, byte₁, ...] compares distance first, then key.
local instance : Min Key := minOfLe

private def ranked (key : Key) (limit : Nat) (candidates : List Key) : List Key :=
  candidates.filterMap fun c => (boundedDistance key c limit).map (· :: c)

private theorem mem_ranked {r key : Key} {limit : Nat} {cs : List Key} :
    r ∈ ranked key limit cs ↔ ∃ c ∈ cs, distance key c ≤ limit ∧ distance key c :: c = r := by
  simp only [ranked, List.mem_filterMap, Option.map_eq_some_iff, bounded_iff]
  constructor
  · rintro ⟨c, hc, d, ⟨rfl, hd⟩, hr⟩; exact ⟨c, hc, hd, hr⟩
  · rintro ⟨c, hc, hd, hr⟩; exact ⟨c, hc, _, ⟨rfl, hd⟩, hr⟩

def suggest (key : Key) (limit : Nat) (cs : List Key) : Option Key :=
  (ranked key limit cs).min?.map List.tail

/-- SUG-1, threshold and optimality. Tied keys are ordered by their bytes, not arrival. -/
theorem suggest_iff {key c : Key} {limit : Nat} {cs : List Key} :
    suggest key limit cs = some c ↔ c ∈ cs ∧ distance key c ≤ limit ∧
      ∀ y ∈ cs, distance key y ≤ limit →
        distance key c < distance key y ∨ distance key c = distance key y ∧ c ≤ y := by
  simp only [suggest, Option.map_eq_some_iff, List.min?_eq_some_iff]
  constructor
  · rintro ⟨r, ⟨hr, hmin⟩, hc⟩
    obtain ⟨x, hx, hd, rfl⟩ := mem_ranked.1 hr
    change x = c at hc; subst c
    exact ⟨hx, hd, fun y hy hdy => List.cons_le_cons_iff.1 (hmin _ (mem_ranked.2 ⟨y, hy, hdy, rfl⟩))⟩
  · rintro ⟨hc, hd, hmin⟩
    refine ⟨distance key c :: c, ⟨mem_ranked.2 ⟨c, hc, hd, rfl⟩, ?_⟩, rfl⟩
    intro r hr
    obtain ⟨y, hy, hdy, rfl⟩ := mem_ranked.1 hr
    exact List.cons_le_cons_iff.2 (hmin y hy hdy)

/-- A suggestion exists exactly when some candidate meets the inclusive threshold. -/
theorem suggest_none_iff {key : Key} {limit : Nat} {cs : List Key} :
    suggest key limit cs = none ↔ ∀ c ∈ cs, limit < distance key c := by
  simp only [suggest, Option.map_eq_none_iff, List.min?_eq_none_iff, List.eq_nil_iff_forall_not_mem,
    mem_ranked]
  constructor
  · intro h c hc; apply Nat.lt_of_not_ge; intro hd; exact h _ ⟨c, hc, hd, rfl⟩
  · rintro h _ ⟨c, hc, hd, _⟩; exact Nat.not_le_of_lt (h c hc) hd

/-- Permuting, repeating or deduplicating candidates cannot change the answer. -/
theorem suggest_congr {key : Key} {limit : Nat} {cs ds : List Key}
    (h : ∀ c, c ∈ cs ↔ c ∈ ds) : suggest key limit cs = suggest key limit ds := by
  cases he : suggest key limit cs with
  | none => symm; exact suggest_none_iff.2 fun c hc => suggest_none_iff.1 he c ((h c).2 hc)
  | some c =>
    obtain ⟨hc, hd, hm⟩ := suggest_iff.1 he
    symm; exact suggest_iff.2 ⟨(h c).1 hc, hd, fun y hy => hm y ((h y).2 hy)⟩

end Deburr.Suggest
