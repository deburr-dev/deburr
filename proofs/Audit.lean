import Deburr
import Lean

/-!
Axiom audit. Every theorem in namespace `Deburr` may depend only on Lean's three standard axioms
(`propext`, `Classical.choice`, `Quot.sound`). `sorryAx`, `Lean.ofReduceBool` (native_decide) and
any user axiom fail the build. Run by `lake build Audit`.
-/
open Lean Elab Command

elab "#audit_deburr" : command => do
  let env ← getEnv
  let allowed : List Name := [`propext, `Classical.choice, `Quot.sound]
  let mut theorems : Array Name := #[]
  for (name, ci) in env.constants.map₁.toList do
    if `Deburr |>.isPrefixOf name then
      match ci with
      | .thmInfo _ => theorems := theorems.push name
      | .axiomInfo _ => throwError "user axiom {name}"
      | _ => pure ()
  let mut bad : Nat := 0
  for t in theorems do
    let axs ← collectAxioms t
    for a in axs do
      unless allowed.contains a do
        logError m!"{t} depends on {a}"
        bad := bad + 1
  if bad > 0 then throwError "axiom violations: {bad}"
  logInfo m!"audit: {theorems.size} theorems, axioms within {allowed}"

#audit_deburr
