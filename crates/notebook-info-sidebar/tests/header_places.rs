use notebook_info_sidebar::{HeaderPlace, HeaderRoom, NoteTextOnScreen, place_headers};
use notebook_model::{Id, NoteId, Time};

fn note(number: u8) -> NoteId {
    NoteId::new(Id::new(
        Time::from_unix_millis(1_700_000_000_000),
        [number; 10],
    ))
}

const ROOM: HeaderRoom = HeaderRoom {
    pin_top: 54.0,
    bottom: 600.0,
};

fn text(number: u8, top: f32, bottom: f32) -> NoteTextOnScreen {
    NoteTextOnScreen {
        note: note(number),
        top,
        bottom,
    }
}

fn header(number: u8, top: f32) -> HeaderPlace {
    HeaderPlace {
        note: note(number),
        top,
    }
}

#[test]
fn a_header_sits_just_above_its_note_s_first_line() {
    assert_eq!(
        place_headers(&[text(1, 300.0, 500.0)], ROOM),
        [header(1, 256.0)]
    );
}

#[test]
fn the_header_of_the_note_being_read_stays_pinned_below_the_top() {
    assert_eq!(
        place_headers(&[text(1, -400.0, 500.0)], ROOM),
        [header(1, 54.0)]
    );
}

#[test]
fn a_pinned_header_leaves_with_its_note_s_last_line() {
    assert_eq!(
        place_headers(&[text(1, -400.0, 80.0)], ROOM),
        [header(1, 36.0)]
    );
}

#[test]
fn a_pinned_header_is_pushed_out_by_the_next_header() {
    assert_eq!(
        place_headers(&[text(1, -400.0, 300.0), text(2, 120.0, 900.0)], ROOM),
        [header(1, 32.0), header(2, 76.0)]
    );
}

#[test]
fn a_header_shows_only_while_its_note_s_text_is_in_view() {
    assert_eq!(
        place_headers(
            &[
                text(1, -900.0, 54.0),
                text(2, 100.0, 400.0),
                text(3, 600.0, 900.0)
            ],
            ROOM
        ),
        [header(2, 56.0)]
    );
}
