/-!
# Pack admission and selection (claims ADM-1 .. ADM-5, SEL-1 .. SEL-4)

There is no registry before 1.0 (docs/design/01). Packs embedded in the binary are trusted by the
build. A local pack file is admitted only if its digest is pinned in config, or the user approved
exactly that digest (interactively; the approval records the digest). A pin dominates: a digest that
differs from a pin is refused even if it was once approved. Format and engine-version
compatibility are checked first and cannot be overridden.
Digests are modelled as natural numbers (big-endian 256-bit integers in Rust).
-/
namespace Deburr.Admit

structure Candidate where
  id : Nat
  digest : Nat
  revision : Nat
  /-- The pack format number is one this engine reads. -/
  formatOk : Bool
  /-- The engine is new enough for the pack's `engine_min` and rules. -/
  engineOk : Bool
  deriving DecidableEq, Repr

structure Trust where
  /-- `(pack id, digest)` pairs pinned in config. -/
  pins : List (Nat × Nat)
  /-- `(pack id, digest)` pairs the user approved interactively and the host recorded. -/
  approvals : List (Nat × Nat)
  deriving Repr

inductive Verdict where
  | admittedByPin
  | admittedByApproval
  | refusedFormat
  | refusedEngine
  | refusedPinMismatch
  | needsApproval
  deriving DecidableEq, Repr

def hasPin (t : Trust) (id : Nat) : Bool := t.pins.any (fun p => p.1 == id)
def pinned (t : Trust) (id digest : Nat) : Bool := t.pins.any (fun p => p.1 == id && p.2 == digest)
def approved (t : Trust) (id digest : Nat) : Bool := t.approvals.any (fun p => p.1 == id && p.2 == digest)

def admit (t : Trust) (c : Candidate) : Verdict :=
  if !c.formatOk then .refusedFormat
  else if !c.engineOk then .refusedEngine
  else if pinned t c.id c.digest then .admittedByPin
  else if hasPin t c.id then .refusedPinMismatch
  else if approved t c.id c.digest then .admittedByApproval
  else .needsApproval

def Verdict.admitted : Verdict → Bool
  | .admittedByPin | .admittedByApproval => true
  | _ => false

/-- ADM-1: nothing is admitted unless its digest is pinned or exactly approved. -/
theorem admitted_is_trusted (t : Trust) (c : Candidate) (h : (admit t c).admitted = true) :
    pinned t c.id c.digest = true ∨ approved t c.id c.digest = true := by
  cases hf : c.formatOk <;> cases he : c.engineOk <;> cases hp : pinned t c.id c.digest <;>
    cases hh : hasPin t c.id <;> cases ha : approved t c.id c.digest <;>
    simp_all [admit, Verdict.admitted]

/-- ADM-2: a pin dominates approvals: a digest that is not the pinned one is never admitted. -/
theorem pin_dominates (t : Trust) (c : Candidate) (hp : hasPin t c.id = true)
    (hn : pinned t c.id c.digest = false) : (admit t c).admitted = false := by
  cases hf : c.formatOk <;> cases he : c.engineOk <;> simp_all [admit, Verdict.admitted]

/-- ADM-3: an incompatible pack is refused whatever the trust. -/
theorem incompatible_refused (t : Trust) (c : Candidate) (h : (c.formatOk && c.engineOk) = false) :
    (admit t c).admitted = false := by
  unfold admit
  cases hf : c.formatOk <;> cases he : c.engineOk <;> simp_all [Verdict.admitted]

/-- ADM-4: a pinned, compatible pack with the pinned digest is admitted without asking anyone. -/
theorem pinned_admitted (t : Trust) (c : Candidate) (hf : c.formatOk = true) (he : c.engineOk = true)
    (hp : pinned t c.id c.digest = true) : admit t c = .admittedByPin := by
  simp [admit, hf, he, hp]

theorem pinned_has_pin (t : Trust) (id d : Nat) (h : pinned t id d = true) : hasPin t id = true := by
  simp only [pinned, hasPin, List.any_eq_true, Bool.and_eq_true] at *
  obtain ⟨p, hp, h1, _⟩ := h
  exact ⟨p, hp, h1⟩

/-- ADM-5: with no pin and no approval a compatible pack is never admitted silently. -/
theorem untrusted_needs_approval (t : Trust) (c : Candidate) (hf : c.formatOk = true)
    (he : c.engineOk = true) (hp : hasPin t c.id = false) (ha : approved t c.id c.digest = false) :
    admit t c = .needsApproval := by
  have hp' : pinned t c.id c.digest = false := by
    cases h : pinned t c.id c.digest
    · rfl
    · have := pinned_has_pin t c.id c.digest h; simp_all
  simp [admit, hf, he, hp', hp, ha]

/-! ## Selection among admitted packs for one tool -/

structure Admitted where
  /-- A user-supplied pack outranks the embedded one. -/
  isLocal : Bool
  revision : Nat
  digest : Nat
  deriving DecidableEq, Repr

def Admitted.lt (a b : Admitted) : Bool :=
  (!a.isLocal && b.isLocal) ||
  (a.isLocal == b.isLocal && (a.revision < b.revision || (a.revision == b.revision && a.digest < b.digest)))

def pick (best : Option Admitted) (c : Admitted) : Option Admitted :=
  match best with
  | none => some c
  | some b => if b.lt c then some c else some b

def select (l : List Admitted) : Option Admitted := l.foldl pick none

theorem lt_irrefl (a : Admitted) : a.lt a = false := by
  cases a; simp [Admitted.lt]

theorem lt_trans (a b c : Admitted) : a.lt b = true → b.lt c = true → a.lt c = true := by
  cases a with | mk a1 a2 a3 => cases b with | mk b1 b2 b3 => cases c with | mk c1 c2 c3 =>
  cases a1 <;> cases b1 <;> cases c1 <;> simp [Admitted.lt] <;> omega

theorem lt_total (a b : Admitted) : a.lt b = true ∨ b.lt a = true ∨ a = b := by
  cases a with | mk a1 a2 a3 => cases b with | mk b1 b2 b3 =>
  cases a1 <;> cases b1 <;> simp [Admitted.lt] <;> omega

theorem fold_inv (l : List Admitted) : ∀ acc : Admitted, ∃ r,
    l.foldl pick (some acc) = some r ∧ (r = acc ∨ r ∈ l) ∧ ∀ y ∈ acc :: l, r.lt y = false := by
  induction l with
  | nil => intro acc; exact ⟨acc, rfl, Or.inl rfl, by simp [lt_irrefl]⟩
  | cons c t ih =>
    intro acc
    by_cases hlt : acc.lt c = true
    · obtain ⟨r, hr, h1, h2⟩ := ih c
      have e : (c :: t).foldl pick (some acc) = t.foldl pick (some c) := by simp [List.foldl, pick, hlt]
      refine ⟨r, by rw [e]; exact hr, ?_, ?_⟩
      · rcases h1 with h1 | h1
        · exact Or.inr (by simp [h1])
        · exact Or.inr (List.mem_cons_of_mem _ h1)
      · intro y hy
        rcases List.mem_cons.1 hy with rfl | hy
        · -- y = acc: r ≥ c > acc
          cases hra : r.lt y
          · rfl
          · have := h2 c (by simp)
            have := lt_trans _ _ _ hra hlt
            simp_all
        · exact h2 y (by simpa using hy)
    · have hlt' : acc.lt c = false := by simpa using hlt
      obtain ⟨r, hr, h1, h2⟩ := ih acc
      have e : (c :: t).foldl pick (some acc) = t.foldl pick (some acc) := by simp [List.foldl, pick, hlt']
      refine ⟨r, by rw [e]; exact hr, ?_, ?_⟩
      · rcases h1 with h1 | h1
        · exact Or.inl h1
        · exact Or.inr (List.mem_cons_of_mem _ h1)
      · intro y hy
        rcases List.mem_cons.1 hy with rfl | hy
        · exact h2 _ (by simp)
        · rcases List.mem_cons.1 hy with rfl | hy
          · -- y = c: not (acc < c); r ≥ acc
            cases hrc : r.lt y
            · rfl
            · have hra := h2 acc (by simp)
              rcases lt_total y acc with h | h | h
              · have := lt_trans _ _ _ hrc h; simp_all
              · simp_all
              · subst h; simp_all
          · exact h2 y (by simp [hy])

/-- SEL-1: the selected pack is one of the admitted candidates and no candidate outranks it. -/
theorem select_spec (l : List Admitted) (x : Admitted) (h : select l = some x) :
    x ∈ l ∧ ∀ y ∈ l, x.lt y = false := by
  cases l with
  | nil => simp [select] at h
  | cons c t =>
    obtain ⟨r, hr, h1, h2⟩ := fold_inv t c
    have : select (c :: t) = some r := by simpa [select, List.foldl, pick] using hr
    rw [this] at h; cases h
    refine ⟨?_, fun y hy => h2 y (by simpa using hy)⟩
    rcases h1 with h1 | h1 <;> simp [h1]

/-- SEL-2: with no candidates nothing is selected, and with some candidate something is. -/
theorem select_none_iff (l : List Admitted) : select l = none ↔ l = [] := by
  cases l with
  | nil => simp [select]
  | cons c t =>
    obtain ⟨r, hr, _⟩ := fold_inv t c
    have : select (c :: t) = some r := by simpa [select, List.foldl, pick] using hr
    simp [this]

/-- SEL-3: the selection is unique: two maximal members are equal. -/
theorem select_unique {l : List Admitted} {x x' : Admitted}
    (hx : x ∈ l ∧ ∀ y ∈ l, x.lt y = false) (hx' : x' ∈ l ∧ ∀ y ∈ l, x'.lt y = false) : x = x' := by
  have a := hx.2 x' hx'.1
  have b := hx'.2 x hx.1
  rcases lt_total x x' with h | h | h <;> simp_all

/-- SEL-4 (REG-4): selection does not depend on candidate order. -/
theorem select_perm {l l' : List Admitted} (h : l.Perm l') : select l = select l' := by
  cases hs : select l with
  | none =>
    rw [select_none_iff] at hs; subst hs
    have : l' = [] := List.Perm.eq_nil h.symm
    simp [this, select]
  | some x =>
    have hx := select_spec l x hs
    have hne : l' ≠ [] := by
      intro e; subst e; have := List.Perm.eq_nil h; simp_all
    cases hs' : select l' with
    | none => rw [select_none_iff] at hs'; exact absurd hs' hne
    | some x' =>
      have hx' := select_spec l' x' hs'
      congr 1
      exact select_unique hx ⟨h.mem_iff.2 hx'.1, fun y hy => hx'.2 y (h.mem_iff.1 hy)⟩

end Deburr.Admit
