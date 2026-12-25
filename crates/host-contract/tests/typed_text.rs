use host_contract::can_be_typed;

#[test]
fn letters_a_space_and_an_emoji_can_be_typed() {
    assert_eq!(["a", "å", " ", "😀"].map(can_be_typed), [true; 4]);
}

#[test]
fn no_text_and_text_with_a_control_character_cannot_be_typed() {
    assert_eq!(
        ["", "\u{8}", "\r", "\t", "\u{1b}", "\u{7f}", "a\r"].map(can_be_typed),
        [false; 7]
    );
}
