use crate::InputOffset;

/// How many UTF-16 code units of `text` come before `offset`, for a platform that counts in them.
///
/// An offset inside a character counts from that character's start, and one beyond the end counts as the end.
#[must_use]
pub fn utf16_from_input_offset(text: &str, offset: InputOffset) -> usize {
    text.char_indices()
        .take_while(|(start, character)| start + character.len_utf8() <= offset.0)
        .map(|(_, character)| character.len_utf16())
        .sum()
}

/// The input offset in `text` after `units` UTF-16 code units, for a platform that counts in them.
///
/// A count that ends between the two units of one character gives that character's start, and one beyond the end
/// gives the end.
#[must_use]
pub fn input_offset_from_utf16(text: &str, units: usize) -> InputOffset {
    let mut units_so_far = 0;
    for (start, character) in text.char_indices() {
        units_so_far += character.len_utf16();
        if units_so_far > units {
            return InputOffset(start);
        }
    }
    InputOffset(text.len())
}
