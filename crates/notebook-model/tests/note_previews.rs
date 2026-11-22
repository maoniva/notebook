use notebook_model::note_preview;

#[test]
fn a_note_preview_is_the_first_text_that_is_not_blank_trimmed() {
    assert_eq!(
        note_preview(["", " \t", "  Groceries\u{a0} ", "Eggs"]),
        Some("Groceries".to_owned())
    );
}

#[test]
fn a_blank_note_has_no_preview() {
    assert_eq!(note_preview(["\u{3000}", ""]), None);
    assert_eq!(note_preview(std::iter::empty::<&str>()), None);
}

#[test]
fn a_note_preview_is_cut_at_60_characters() {
    let long = "é".repeat(70);
    assert_eq!(note_preview([long.as_str()]), Some("é".repeat(60)));
}
