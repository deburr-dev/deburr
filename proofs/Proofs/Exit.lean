import Proofs.Verdict
import Deburr.Exit

namespace Proofs.Exit
open Aeneas Aeneas.Std deburr_kernel
open Proofs.Verdict (sev)

private def reaches (f s : verdict.Sev) := (sev f).le (sev s)

theorem ge_spec (s f : verdict.Sev) :
    core.cmp.PartialOrd.ge.trait_default verdict.Sev.Insts.CoreCmpPartialOrdSev s f = .ok (reaches f s) := by
  cases s <;> cases f <;>
    simp [core.cmp.PartialOrd.ge.trait_default, core.cmp.PartialOrd.ge.default,
      core.cmp.PartialOrd.ge_body, verdict.Sev.Insts.CoreCmpPartialOrdSev.partial_cmp,
      verdict.Sev.Insts.CoreCmpOrd.cmp, verdict.Sev.read_discriminant, reaches,
      sev, Deburr.Verdict.Sev.le, Deburr.Verdict.Sev.rank] <;> decide

/-- The index increment cannot saturate on the continue branch: a Rust slice's length fits usize. -/
theorem next_index (i : Usize) (h : i.val < Usize.max) :
    (core.num.Usize.saturating_add i 1#usize).val = i.val + 1 := by
  change (min (UScalar.max .Usize) (i.val + (1#usize).val)) % (2 ^ UScalarTy.Usize.numBits) = i.val + 1
  have h' : i.val + 1 ≤ Usize.max := by omega
  rw [UScalar.max_USize_eq, show (1#usize).val = 1 by simp, Nat.min_eq_right h', Nat.mod_eq_of_lt]
  simp only [Usize.max, Usize.numBits] at h
  omega

theorem exit_spec (f : verdict.Sev) (xs : Slice verdict.Sev) (failed : Bool) :
    exit.exit_status f xs failed ⦃ r => r.val = Deburr.Exit.exit (sev f) (xs.val.map sev) failed ⦄ := by
  cases failed with
  | true => simp [exit.exit_status, Deburr.Exit.exit]
  | false =>
    unfold exit.exit_status exit.exit_status_loop
    simp only [Deburr.Exit.exit, Bool.false_eq_true, ite_false, List.any_map]
    let test := reaches f
    change loop (exit.exit_status_loop.body f xs) 0#usize ⦃ r => r.val = if xs.val.any test then 1 else 0 ⦄
    apply loop.spec_decr_nat (fun i : Usize => xs.val.length - i.val)
      (fun i => (xs.val.drop i.val).any test = xs.val.any test)
    · intro i inv
      unfold exit.exit_status_loop.body
      simp only [core.slice.Slice.get, core.slice.index.Usize.get,
                 Slice.getElem?_Usize_eq, bind_ok]
      by_cases hi : i.val < xs.val.length
      · rw [List.getElem?_eq_getElem hi]
        simp only [ge_spec, bind_ok]
        rw [List.drop_eq_getElem_cons hi, List.any_cons] at inv
        cases ht : test xs.val[i.val] with
        | true => simp_all [test]
        | false =>
          have hn := next_index i (Nat.lt_of_lt_of_le hi xs.property)
          simp_all [test, lift]
          omega
      · have hout := Nat.le_of_not_gt hi
        rw [List.getElem?_eq_none hout]
        rw [List.drop_eq_nil_iff.mpr hout] at inv
        simp_all
    · simp

/-- Compose the two actual decisions, with the default fail threshold and a single finding. -/
theorem outside_range_never_fails (k : verdict.Kind) (st : version.Standing) (s : verdict.Sev)
    (hk : (Proofs.Verdict.kind k).weakenable = true)
    (ho : Deburr.Verdict.outside (Proofs.Verdict.standing st) = true) :
    (do let r ← verdict.verdict k st s
        exit.exit_status .Error (Slice.from [r] (by scalar_tac)) false) ⦃ code => code.val = 0 ⦄ := by
  apply WP.spec_bind (Proofs.Verdict.verdict_spec k st s)
  intro r hr
  apply WP.spec_mono (exit_spec _ _ _)
  intro code hc
  simp only [Slice.from_val, List.map_cons, List.map_nil] at hc
  rw [hr] at hc
  exact hc.trans (Deburr.Exit.outside_range_never_fails _ _ _ hk ho)

end Proofs.Exit
