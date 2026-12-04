/-!
# Spans (claims SPAN-1 .. SPAN-3)

A span is a half-open byte range. `contains` is the containment order and `hull` is the smallest
span containing two spans (used to merge labels and to give a node its extent).
-/
namespace Deburr.Span

structure Span where
  start : Nat
  stop : Nat
  deriving DecidableEq, Repr

/-- Well-formed: `start ≤ stop`. -/
def Span.wf (s : Span) : Prop := s.start ≤ s.stop

/-- `outer` contains `inner`. -/
def contains (outer inner : Span) : Prop := outer.start ≤ inner.start ∧ inner.stop ≤ outer.stop

instance (o i : Span) : Decidable (contains o i) := by unfold contains; infer_instance

def hull (a b : Span) : Span := ⟨min a.start b.start, max a.stop b.stop⟩

/-- Spans are disjoint (touching is allowed). -/
def disjoint (a b : Span) : Prop := a.stop ≤ b.start ∨ b.stop ≤ a.start

/-- SPAN-1: containment is a preorder, antisymmetric on well-formed spans. -/
theorem contains_refl (s : Span) : contains s s := ⟨Nat.le_refl _, Nat.le_refl _⟩

theorem contains_trans {a b c : Span} (h1 : contains a b) (h2 : contains b c) : contains a c :=
  ⟨Nat.le_trans h1.1 h2.1, Nat.le_trans h2.2 h1.2⟩

theorem contains_antisymm {a b : Span} (h1 : contains a b) (h2 : contains b a) : a = b := by
  cases a; cases b; simp [contains] at *; omega

/-- SPAN-2: the hull is the least upper bound for containment, and is well-formed. -/
theorem hull_contains_left (a b : Span) : contains (hull a b) a := by
  simp only [contains, hull]; omega

theorem hull_contains_right (a b : Span) : contains (hull a b) b := by
  simp only [contains, hull]; omega

theorem hull_least {a b c : Span} (ha : contains c a) (hb : contains c b) : contains c (hull a b) := by
  simp only [contains, hull] at *; omega

theorem hull_wf {a b : Span} (ha : a.wf) (hb : b.wf) : (hull a b).wf := by
  simp only [Span.wf, hull] at *; omega

theorem hull_comm (a b : Span) : hull a b = hull b a := by
  simp [hull, Nat.min_comm, Nat.max_comm]

/-- SPAN-3: well-formed disjoint spans are never in strict containment of each other unless empty:
two non-empty disjoint spans do not contain one another. -/
theorem disjoint_not_contains {a b : Span} (hd : disjoint a b) (hb : b.start < b.stop) :
    ¬ contains a b := by
  simp only [disjoint, contains] at *; omega

end Deburr.Span
