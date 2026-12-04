/-!
# Finding order (claims ORD-1, ORD-2)

Output order is a function of (file, start, end, code, message) only. `sortKeys` is a stable-free
total order sort: because the key order is total and antisymmetric, the sorted list is unique, so
the result does not depend on the order in which findings were produced (ORD-1).
Strings are modelled by their rank; the Rust kernel compares message bytes lexicographically.
-/
namespace Deburr.Order

structure Key where
  file : Nat
  start : Nat
  stop : Nat
  code : Nat
  msg : Nat
  deriving DecidableEq, Repr

def Key.le (a b : Key) : Bool :=
  a.file < b.file || (a.file == b.file &&
  (a.start < b.start || (a.start == b.start &&
  (a.stop < b.stop || (a.stop == b.stop &&
  (a.code < b.code || (a.code == b.code && a.msg ≤ b.msg)))))))

theorem le_total (a b : Key) : (a.le b || b.le a) = true := by
  cases a; cases b; simp only [Key.le, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq]; omega

theorem le_trans (a b c : Key) : a.le b = true → b.le c = true → a.le c = true := by
  cases a; cases b; cases c; simp only [Key.le, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq]; omega

theorem le_antisymm (a b : Key) : a.le b = true → b.le a = true → a = b := by
  cases a; cases b; simp only [Key.le, Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq, Key.mk.injEq]; omega

def sortKeys (l : List Key) : List Key := l.mergeSort Key.le

/-- ORD-2: sorting loses and invents nothing. -/
theorem sort_perm (l : List Key) : (sortKeys l).Perm l := List.mergeSort_perm l Key.le

/-- ORD-2: the result is ordered. -/
theorem sort_sorted (l : List Key) : (sortKeys l).Pairwise (fun a b => a.le b = true) :=
  List.pairwise_mergeSort (fun a b c => le_trans a b c) le_total l

/-- ORD-1: the output is a function of the multiset of findings, not of discovery order. -/
theorem sort_perm_invariant {l l' : List Key} (h : l.Perm l') : sortKeys l = sortKeys l' := by
  apply List.Perm.eq_of_pairwise (le := fun a b => a.le b = true)
  · intro a b _ _ h1 h2; exact le_antisymm a b h1 h2
  · exact sort_sorted l
  · exact sort_sorted l'
  · exact ((sort_perm l).trans h).trans (sort_perm l').symm

theorem sort_idempotent (l : List Key) : sortKeys (sortKeys l) = sortKeys l :=
  sort_perm_invariant (sort_perm l)

end Deburr.Order
