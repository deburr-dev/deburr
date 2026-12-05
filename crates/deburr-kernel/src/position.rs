//! Byte offset to (line, column) and back. Lean: `Deburr.Position` (POS-1 .. POS-5).
//!
//! Offsets are the only stored form. A column counts the weight of every byte of the line before
//! the offset, in one of three units. An offset past the end is the end of the document, so every
//! function is total. Lines and columns are 0-based; renderers add one.

use alloc::vec::Vec;

/// The unit a column is counted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnUnit {
    /// UTF-8 bytes.
    Bytes,
    /// Unicode scalar values (continuation bytes weigh nothing).
    Scalars,
    /// UTF-16 code units (LSP, SARIF): a four-byte lead weighs two.
    Utf16,
}

/// A 0-based line and column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    /// Line index.
    pub line: u32,
    /// Column in the requested unit.
    pub column: u32,
}

/// Lean `byteW`, `scalarW`, `utf16W`.
#[must_use]
pub const fn weight(unit: ColumnUnit, byte: u8) -> u32 {
    let continuation = byte & 0xC0 == 0x80;
    match unit {
        ColumnUnit::Bytes => 1,
        ColumnUnit::Scalars => {
            if continuation {
                0
            } else {
                1
            }
        }
        ColumnUnit::Utf16 => {
            if continuation {
                0
            } else if byte >= 0xF0 {
                2
            } else {
                1
            }
        }
    }
}

/// Byte offset of each line start. The first entry is always 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineIndex {
    starts: Vec<u32>,
}

impl LineIndex {
    /// Index `text`. `None` when the text is longer than `u32::MAX` bytes (refused at the edge).
    #[must_use]
    pub fn new(text: &[u8]) -> Option<Self> {
        u32::try_from(text.len()).ok()?;
        let mut starts = Vec::new();
        starts.push(0);
        let mut i: usize = 0;
        while let Some(byte) = text.get(i) {
            i = i.saturating_add(1);
            if *byte == b'\n' {
                starts.push(u32::try_from(i).ok()?);
            }
        }
        Some(Self { starts })
    }

    /// Number of lines (newlines + 1). Lean `lineCount`.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// Index of the last line start at or before `offset`.
    fn line_of(&self, offset: u32) -> usize {
        // Invariant: starts[lo] <= offset, and every start at or after `hi` is > offset.
        let mut lo: usize = 0;
        let mut hi: usize = self.starts.len();
        while hi.saturating_sub(lo) > 1 {
            let mid = lo.saturating_add(hi.saturating_sub(lo).checked_div(2).unwrap_or(0));
            match self.starts.get(mid) {
                Some(start) if *start <= offset => lo = mid,
                Some(_) | None => hi = mid,
            }
        }
        lo
    }

    /// Lean `scan`: the position of `offset` (clamped to the end of `text`) in `unit`.
    /// `text` must be the text this index was built from.
    #[must_use]
    pub fn locate(&self, text: &[u8], offset: u32, unit: ColumnUnit) -> Position {
        let end = u32::try_from(text.len()).unwrap_or(u32::MAX);
        let offset = offset.min(end);
        let line = self.line_of(offset);
        let start = self.starts.get(line).copied().unwrap_or(0);
        let mut column: u32 = 0;
        let mut i = usize::try_from(start).unwrap_or(usize::MAX);
        let stop = usize::try_from(offset).unwrap_or(usize::MAX);
        while i < stop {
            if let Some(byte) = text.get(i) {
                column = column.saturating_add(weight(unit, *byte));
            }
            i = i.saturating_add(1);
        }
        Position {
            line: u32::try_from(line).unwrap_or(u32::MAX),
            column,
        }
    }

    /// Lean `toOffset` (byte unit): the offset of (line, column). A line past the last is the end
    /// of the document; the column is not clamped to the line.
    #[must_use]
    pub fn offset(&self, text_len: u32, line: u32, column: u32) -> u32 {
        let Ok(i) = usize::try_from(line) else {
            return text_len;
        };
        match self.starts.get(i) {
            Some(start) => start.saturating_add(column),
            None => text_len,
        }
    }
}
