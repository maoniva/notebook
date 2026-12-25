use notebook_drawing::{NEW_NOTE_CONTROL_HEIGHT, NOTE_VIEW_MARGINS};

#[test]
fn at_the_default_note_spacing_the_new_note_control_is_no_taller_than_the_last_note_views_bottom_margin()
 {
    let bottom_margin = NOTE_VIEW_MARGINS.bottom_margin;

    assert!(
        NEW_NOTE_CONTROL_HEIGHT <= bottom_margin,
        "the new note control is {NEW_NOTE_CONTROL_HEIGHT} tall, and the smallest bottom margin {bottom_margin}"
    );
}
