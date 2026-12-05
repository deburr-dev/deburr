import Extracted.DeburrKernel
import Deburr.Verdict

namespace Proofs.Verdict
open Aeneas Aeneas.Std deburr_kernel

def kind : verdict.Kind → Deburr.Verdict.Kind
  | .UnknownKey => .unknownKey | .UnknownSection => .unknownSection
  | .WrongType => .wrongType | .BadValue => .badValue | .NeedsNewer => .needsNewer
  | .Removed => .removed | .Deprecated => .deprecated | .Syntax => .syntax | .DuplicateKey => .duplicateKey

def standing : version.Standing → Deburr.Version.Standing
  | .Verified => .verified | .Newer => .newer | .Older => .older | .Assumed => .assumed

def sev : verdict.Sev → Deburr.Verdict.Sev
  | .Info => .info | .Warning => .warning | .Error => .error

private def level : verdict.Level → Deburr.Verdict.Level
  | .Off => .off | .At s => .at (sev s)

/-- Compute the cap through Rust's derived order and the Aeneas model of `Ord::min`. -/
theorem warning_cap (s : verdict.Sev) :
    core.cmp.Ord.min.trait_default verdict.Sev.Insts.CoreCmpOrd s .Warning =
      .ok (match s with | .Error => .Warning | other => other) := by
  cases s <;> simp [core.cmp.Ord.min.trait_default, core.cmp.Ord.min.default,
    core.cmp.Ord.min_body, core.cmp.PartialOrd.lt_body, verdict.Sev.Insts.CoreCmpPartialOrdSev.partial_cmp,
    verdict.Sev.Insts.CoreCmpOrd.cmp, verdict.Sev.read_discriminant] <;> decide

theorem verdict_spec (k : verdict.Kind) (st : version.Standing) (s : verdict.Sev) :
    verdict.verdict k st s ⦃ r => sev r = Deburr.Verdict.verdict (kind k) (standing st) (sev s) ⦄ := by
  cases k <;> cases st <;> cases s <;>
    simp [verdict.verdict, verdict.Kind.impl.weakenable, verdict.outside, kind, standing, sev,
      Deburr.Verdict.verdict, Deburr.Verdict.Kind.weakenable, Deburr.Verdict.outside,
      Deburr.Verdict.Sev.min, Deburr.Verdict.Sev.rank, warning_cap]

theorem judge_spec (free : Bool) (k : verdict.Kind) (st : version.Standing) (s : verdict.Sev) :
    verdict.judge free k st s ⦃ r => r.map sev = Deburr.Verdict.judge free (kind k) (standing st) (sev s) ⦄ := by
  cases free with
  | true => simp [verdict.judge, Deburr.Verdict.judge]
  | false =>
    simp only [verdict.judge, Bool.false_eq_true, ite_false, Deburr.Verdict.judge]
    apply WP.spec_bind (verdict_spec k st s)
    intro r hr
    simp [hr]

theorem resolve_spec (syntaxFinding : Bool) (pack : verdict.Sev) (project inline cli : Option verdict.Level) :
    verdict.resolve syntaxFinding pack project inline cli ⦃ r => r.map sev =
      Deburr.Verdict.resolve syntaxFinding (sev pack) (project.map level) (inline.map level) (cli.map level) ⦄ := by
  cases syntaxFinding with
  | true => simp [verdict.resolve, Deburr.Verdict.resolve]
  | false =>
    cases cli with
    | some l => cases l <;> simp [verdict.resolve, Deburr.Verdict.resolve, level,
                                  verdict.Level.impl.apply, Deburr.Verdict.Level.apply]
    | none =>
      cases inline with
      | some l => cases l <;> simp [verdict.resolve, Deburr.Verdict.resolve, level,
                                   verdict.Level.impl.apply, Deburr.Verdict.Level.apply]
      | none =>
        cases project with
        | none => simp [verdict.resolve, Deburr.Verdict.resolve]
        | some l => cases l <;> simp [verdict.resolve, Deburr.Verdict.resolve, level,
                                     verdict.Level.impl.apply, Deburr.Verdict.Level.apply]

end Proofs.Verdict
