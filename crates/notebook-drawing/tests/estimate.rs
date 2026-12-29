use notebook_drawing::{
    NoteContents, NoteDateTypeSettings, TextLayoutEnvironment, TypeSettings, estimated_note_height,
};

const NARROW: TextLayoutEnvironment = TextLayoutEnvironment {
    text_width: 360,
    narrow_room_beside_text: None,
    type_settings: TypeSettings::at_text_size(17),
};

#[test]
fn a_note_of_body_blocks_is_estimated_as_a_line_per_block_and_per_width_of_text() {
    let contents = NoteContents {
        block_count: 3,
        text_bytes: 84,
        ..NoteContents::default()
    };

    assert_eq!(estimated_note_height(contents, NARROW), 5 * 26 + 3 * 8);
}

#[test]
fn each_heading_adds_how_much_taller_it_is_than_a_body_line() {
    let contents = NoteContents {
        block_count: 3,
        text_bytes: 84,
        large_heading_count: 1,
        small_heading_count: 1,
    };

    assert_eq!(estimated_note_height(contents, NARROW), 154 + 24 + 10);
}

#[test]
fn a_note_date_that_shows_adds_its_line_and_the_space_below_it() {
    let contents = NoteContents {
        block_count: 3,
        text_bytes: 84,
        ..NoteContents::default()
    };
    let with_note_date = TextLayoutEnvironment {
        type_settings: TypeSettings {
            note_date: Some(NoteDateTypeSettings {
                size: 10_000,
                space_below: 2,
            }),
            ..NARROW.type_settings
        },
        ..NARROW
    };

    assert_eq!(
        estimated_note_height(contents, with_note_date),
        154 + 34 + 52
    );
}
