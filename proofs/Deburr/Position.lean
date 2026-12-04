/-!
# Positions (claims POS-1 .. POS-5)

A document is a list of bytes (`Nat`, intended `< 256`). `scan w t n` is the (line, column) of byte
offset `n`, where the column counts the weight `w b` of every byte of the line before the offset:
`w = fun _ => 1` is the UTF-8 byte column; `scalarW` and `utf16W` give the other two units.
An offset past the end is the end of the document (the function is total).
Lines and columns are 0-based here; the renderer adds one.
-/

namespace Deburr.Position

/-- Newline byte. -/
def nl : Nat := 10

/-- Byte unit. -/
def byteW (_ : Nat) : Nat := 1
/-- Unicode scalar unit: continuation bytes (`10xxxxxx`) do not start a scalar. -/
def scalarW (b : Nat) : Nat := if b % 256 / 64 = 2 then 0 else 1
/-- UTF-16 code unit: a four-byte lead (`>= 0xF0`) needs a surrogate pair. -/
def utf16W (b : Nat) : Nat := if b % 256 / 64 = 2 then 0 else if 240 ≤ b % 256 then 2 else 1

/-- (line, column) of offset `n`. -/
def scan (w : Nat → Nat) : List Nat → Nat → Nat × Nat
  | _, 0 => (0, 0)
  | [], _ + 1 => (0, 0)
  | b :: t, n + 1 =>
    let p := scan w t n
    if b = nl then (p.1 + 1, p.2) else (p.1, if p.1 = 0 then p.2 + w b else p.2)

/-- Offset of (line, column) in the byte unit, `none`-free: past the last line it is the end. -/
def toOffset : List Nat → Nat × Nat → Nat
  | _, (0, c) => c
  | [], (_ + 1, _) => 0
  | b :: t, (l + 1, c) => if b = nl then 1 + toOffset t (l, c) else 1 + toOffset t (l + 1, c)

/-- Lexicographic order on positions. -/
def lexLe (a b : Nat × Nat) : Prop := a.1 < b.1 ∨ (a.1 = b.1 ∧ a.2 ≤ b.2)

/-- Number of lines in the document (newlines + 1). -/
def lineCount (t : List Nat) : Nat := t.count nl + 1

theorem scan_zero (w : Nat → Nat) (t : List Nat) : scan w t 0 = (0, 0) := by
  cases t <;> rfl

/-- POS-2: the position map is monotone in the offset (for any column unit). -/
theorem scan_mono (w : Nat → Nat) :
    ∀ (t : List Nat) (n m : Nat), n ≤ m → lexLe (scan w t n) (scan w t m) := by
  intro t
  induction t with
  | nil =>
    intro n m h
    cases n <;> cases m <;> simp [scan, lexLe]
  | cons b t ih =>
    intro n m h
    cases n with
    | zero =>
      cases m with
      | zero => simp [scan, lexLe]
      | succ m =>
        simp only [scan]
        by_cases hb : b = nl
        · simp [hb, lexLe]
        · simp only [hb, ite_false, lexLe]
          omega
    | succ n =>
      cases m with
      | zero => omega
      | succ m =>
        have := ih n m (by omega)
        simp only [scan]
        by_cases hb : b = nl
        · simp only [hb, ite_true, lexLe] at *
          omega
        · simp only [hb, ite_false, lexLe] at *
          split <;> split <;> omega

/-- The line component does not depend on the column unit. -/
theorem scan_line_unit (w w' : Nat → Nat) :
    ∀ (t : List Nat) (n : Nat), (scan w t n).1 = (scan w' t n).1 := by
  intro t
  induction t with
  | nil => intro n; cases n <;> simp [scan]
  | cons b t ih =>
    intro n
    cases n with
    | zero => simp [scan]
    | succ n =>
      have := ih n
      simp only [scan]
      by_cases hb : b = nl <;> simp [hb, this]

theorem scan_succ_nl (w : Nat → Nat) (b : Nat) (t : List Nat) (n : Nat) (h : b = nl) :
    scan w (b :: t) (n + 1) = ((scan w t n).1 + 1, (scan w t n).2) := by
  simp [scan, h]

theorem scan_succ_ne (w : Nat → Nat) (b : Nat) (t : List Nat) (n : Nat) (h : b ≠ nl) :
    scan w (b :: t) (n + 1) =
      ((scan w t n).1, if (scan w t n).1 = 0 then (scan w t n).2 + w b else (scan w t n).2) := by
  simp [scan, h]

theorem toOffset_nl (b : Nat) (t : List Nat) (l c : Nat) (h : b = nl) :
    toOffset (b :: t) (l + 1, c) = 1 + toOffset t (l, c) := by
  simp [toOffset, h]

theorem toOffset_ne (b : Nat) (t : List Nat) (l c : Nat) (h : b ≠ nl) :
    toOffset (b :: t) (l + 1, c) = 1 + toOffset t (l + 1, c) := by
  simp [toOffset, h]

/-- POS-1 (bounds): the position of any offset lies inside the document:
line index `< lineCount`, line index `≤` offset, and byte column `≤` offset. -/
theorem scan_bounds :
    ∀ (t : List Nat) (n : Nat), n ≤ t.length →
      (scan byteW t n).1 < lineCount t ∧ (scan byteW t n).1 ≤ n ∧ (scan byteW t n).2 ≤ n := by
  intro t
  induction t with
  | nil => intro n h; cases n <;> simp_all [scan, lineCount]
  | cons b t ih =>
    intro n h
    cases n with
    | zero => simp [scan, lineCount]
    | succ n =>
      obtain ⟨i1, i2, i3⟩ := ih n (by simp at h; omega)
      have hc : (b :: t).count nl = t.count nl + (if b = nl then 1 else 0) := by
        simp [List.count_cons]
      unfold lineCount at *
      rw [hc]
      by_cases hb : b = nl
      · rw [scan_succ_nl _ _ _ _ hb]; simp only [hb, ite_true]; omega
      · rw [scan_succ_ne _ _ _ _ hb]; simp only [hb, ite_false]
        by_cases hl : (scan byteW t n).1 = 0
        · simp only [hl, ite_true, byteW]; omega
        · simp only [hl, ite_false]; omega

/-- Column weights are at most `k` per byte: a smaller unit never exceeds `k` times the byte
column (`k = 1` scalars, `k = 2` UTF-16). -/
theorem scan_col_le (w : Nat → Nat) (k : Nat) (hw : ∀ b, w b ≤ k) :
    ∀ (t : List Nat) (n : Nat), (scan w t n).2 ≤ k * (scan byteW t n).2 := by
  intro t
  induction t with
  | nil => intro n; cases n <;> simp [scan]
  | cons b t ih =>
    intro n
    cases n with
    | zero => simp [scan]
    | succ n =>
      have h1 := ih n
      have h2 := hw b
      have h3 := scan_line_unit w byteW t n
      by_cases hb : b = nl
      · rw [scan_succ_nl _ _ _ _ hb, scan_succ_nl _ _ _ _ hb]; exact h1
      · rw [scan_succ_ne _ _ _ _ hb, scan_succ_ne _ _ _ _ hb]
        by_cases hl : (scan byteW t n).1 = 0
        · have hl' : (scan w t n).1 = 0 := by omega
          simp only [hl, hl', ite_true, byteW]
          rw [Nat.mul_add]; omega
        · have hl' : ¬ (scan w t n).1 = 0 := by omega
          simp only [hl, hl', ite_false]; exact h1

/-- Scalar column never exceeds the byte column. -/
theorem scalar_le_byte (t : List Nat) (n : Nat) :
    (scan scalarW t n).2 ≤ (scan byteW t n).2 := by
  have := scan_col_le scalarW 1 (by intro b; unfold scalarW; split <;> omega) t n
  omega

/-- UTF-16 column is at most twice the byte column. -/
theorem utf16_le_twice_byte (t : List Nat) (n : Nat) :
    (scan utf16W t n).2 ≤ 2 * (scan byteW t n).2 :=
  scan_col_le utf16W 2 (by intro b; unfold utf16W; split <;> (try split) <;> omega) t n

/-- POS-3: round trip, offset → position → offset, in the byte unit, for offsets in the document;
and on the first line the column is the offset. -/
theorem scan_toOffset :
    ∀ (t : List Nat) (n : Nat), n ≤ t.length →
      toOffset t (scan byteW t n) = n ∧ ((scan byteW t n).1 = 0 → (scan byteW t n).2 = n) := by
  intro t
  induction t with
  | nil => intro n h; cases n <;> simp_all [scan, toOffset]
  | cons b t ih =>
    intro n h
    cases n with
    | zero => simp [scan, toOffset]
    | succ n =>
      obtain ⟨h1, h2⟩ := ih n (by simp at h; omega)
      by_cases hb : b = nl
      · rw [scan_succ_nl _ _ _ _ hb]
        refine ⟨?_, by simp⟩
        generalize scan byteW t n = p at h1 h2 ⊢
        obtain ⟨l, c⟩ := p
        simp only at h1 h2 ⊢
        rw [toOffset_nl _ _ _ _ hb]
        omega
      · rw [scan_succ_ne _ _ _ _ hb]
        generalize scan byteW t n = p at h1 h2 ⊢
        obtain ⟨l, c⟩ := p
        simp only at h1 h2 ⊢
        cases l with
        | zero =>
          have := h2 rfl
          simp only [byteW, ite_true]
          refine ⟨?_, fun _ => ?_⟩
          · simp only [toOffset]; omega
          · omega
        | succ l =>
          simp only [Nat.add_one_ne_zero, ite_false]
          refine ⟨?_, fun h => by simp at h⟩
          rw [toOffset_ne _ _ _ _ hb]
          omega

/-- POS-4: a span with `start ≤ end ≤ length` maps to an ordered pair of positions that both lie
inside the document. -/
theorem span_inside (t : List Nat) (s e : Nat) (hse : s ≤ e) (he : e ≤ t.length) :
    lexLe (scan byteW t s) (scan byteW t e) ∧
    (scan byteW t e).1 < lineCount t ∧ (scan byteW t s).1 < lineCount t := by
  have h1 := scan_mono byteW t s e hse
  have h2 := scan_bounds t e he
  have h3 := scan_bounds t s (by omega)
  refine ⟨h1, h2.1, h3.1⟩

/-- POS-5: on a document with no newline, every position is on line 0 with column = offset. -/
theorem no_newline_line0 (t : List Nat) (hn : nl ∉ t) (n : Nat) (h : n ≤ t.length) :
    scan byteW t n = (0, n) := by
  induction t generalizing n with
  | nil => cases n <;> simp_all [scan]
  | cons b t ih =>
    cases n with
    | zero => simp [scan]
    | succ n =>
      have hb : b ≠ nl := fun e => hn (by simp [e])
      have ht : nl ∉ t := fun e => hn (by simp [e])
      have := ih ht n (by simp at h; omega)
      rw [scan_succ_ne _ _ _ _ hb, this]
      simp [byteW]

end Deburr.Position
