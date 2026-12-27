use std::ops::Range;

/// Where `byte` of a text lies once `new_length` bytes stand in place of `replaced`: with
/// the text around it, and at the end of the new text when it lay inside what was replaced.
#[must_use]
pub const fn offset_kept_over(byte: usize, replaced: &Range<usize>, new_length: usize) -> usize {
    if byte <= replaced.start {
        byte
    } else {
        replaced.start + new_length + byte.saturating_sub(replaced.end)
    }
}
