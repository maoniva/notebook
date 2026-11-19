use host_contract::{InputOffset, input_offset_from_utf16, utf16_from_input_offset};

const MIXED_TEXT: &str = "aé😀b";

#[test]
fn an_input_offset_counts_as_utf16_units() {
    let units: Vec<usize> = [0, 1, 3, 7, 8]
        .into_iter()
        .map(|offset| utf16_from_input_offset(MIXED_TEXT, InputOffset(offset)))
        .collect();
    assert_eq!(units, [0, 1, 2, 4, 5]);
}

#[test]
fn an_input_offset_inside_a_character_counts_from_that_characters_start() {
    assert_eq!(utf16_from_input_offset(MIXED_TEXT, InputOffset(2)), 1);
    assert_eq!(utf16_from_input_offset(MIXED_TEXT, InputOffset(5)), 2);
}

#[test]
fn an_input_offset_beyond_the_end_counts_as_the_end() {
    assert_eq!(utf16_from_input_offset(MIXED_TEXT, InputOffset(40)), 5);
}

#[test]
fn utf16_units_become_an_input_offset() {
    let offsets: Vec<InputOffset> = [0, 1, 2, 4, 5]
        .into_iter()
        .map(|units| input_offset_from_utf16(MIXED_TEXT, units))
        .collect();
    assert_eq!(
        offsets,
        [0, 1, 3, 7, 8].map(InputOffset),
    );
}

#[test]
fn utf16_units_between_a_surrogate_pair_become_the_characters_start() {
    assert_eq!(input_offset_from_utf16(MIXED_TEXT, 3), InputOffset(3));
}

#[test]
fn utf16_units_beyond_the_end_become_the_end() {
    assert_eq!(input_offset_from_utf16(MIXED_TEXT, 40), InputOffset(8));
}
