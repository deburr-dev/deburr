import Extracted.DeburrKernel
import Deburr.Span

namespace Proofs.Span
open Aeneas Aeneas.Std deburr_kernel.span

/-- Interpret the actual two u32 endpoints, including arbitrary representation values. -/
def model (s : Span) : Deburr.Span.Span := ⟨s.start.val, s.end.val⟩

theorem contains_spec (a b : Span) :
    Span.impl.contains a b ⦃ r => r = decide (Deburr.Span.contains (model a) (model b)) ⦄ := by
  by_cases hs : a.start.val ≤ b.start.val <;> by_cases he : b.end.val ≤ a.end.val <;>
    simp [Span.impl.contains, Deburr.Span.contains, model,
      show (a.start ≤ b.start) ↔ a.start.val ≤ b.start.val from Iff.rfl,
      show (b.end ≤ a.end) ↔ b.end.val ≤ a.end.val from Iff.rfl, hs, he]

theorem hull_spec (a b : Span) :
    Span.impl.hull a b ⦃ r => model r = Deburr.Span.hull (model a) (model b) ⦄ := by
  by_cases hs : a.start.val ≤ b.start.val <;> by_cases he : b.end.val ≤ a.end.val <;>
    simp [Span.impl.hull, Deburr.Span.hull, model,
      show (a.start ≤ b.start) ↔ a.start.val ≤ b.start.val from Iff.rfl,
      show (a.end ≥ b.end) ↔ b.end.val ≤ a.end.val from Iff.rfl, hs, he] <;> omega

theorem disjoint_spec (a b : Span) :
    Span.impl.disjoint a b ⦃ r => r = true ↔ Deburr.Span.disjoint (model a) (model b) ⦄ := by
  by_cases he : a.end.val ≤ b.start.val <;> by_cases hs : b.end.val ≤ a.start.val <;>
    simp [Span.impl.disjoint, Deburr.Span.disjoint, model,
      show (a.end ≤ b.start) ↔ a.end.val ≤ b.start.val from Iff.rfl,
      show (b.end ≤ a.start) ↔ b.end.val ≤ a.start.val from Iff.rfl, he, hs]

end Proofs.Span
