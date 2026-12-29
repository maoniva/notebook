use notebook_info_sidebar::{HeaderPlace, HeaderRoom, NoteContentOnScreen, place_headers};
use notebook_model::{Id, NoteId, Time};

fn note(number: u8) -> NoteId {
    NoteId::new(Id::new(
        Time::from_unix_millis(1_700_000_000_000),
        [number; 10],
    ))
}

const ROOM: HeaderRoom = HeaderRoom {
    pin_top: 54.0,
    cut_top: 54.0,
    bottom: 600.0,
};

const ROOM_ON_A_PHONE: HeaderRoom = HeaderRoom {
    pin_top: 59.0,
    cut_top: 0.0,
    bottom: 800.0,
};

fn content(number: u8, top: f32, bottom: f32) -> NoteContentOnScreen {
    NoteContentOnScreen {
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
fn a_header_s_top_is_level_with_its_note_s_top() {
    assert_eq!(
        place_headers(&[content(1, 300.0, 500.0)], ROOM),
        [header(1, 300.0)]
    );
}

#[test]
fn the_header_of_a_note_shorter_than_it_is_level_with_the_note_s_top() {
    assert_eq!(
        place_headers(&[content(1, 300.0, 326.0)], ROOM),
        [header(1, 300.0)]
    );
}

#[test]
fn the_header_of_a_note_whose_text_runs_on_stays_pinned_below_the_top() {
    assert_eq!(
        place_headers(&[content(1, -400.0, 500.0)], ROOM),
        [header(1, 54.0)]
    );
}

#[test]
fn a_pinned_header_leaves_with_its_note_s_last_line() {
    assert_eq!(
        place_headers(&[content(1, -400.0, 80.0)], ROOM),
        [header(1, 36.0)]
    );
}

#[test]
fn a_header_gives_way_upwards_to_the_next_one() {
    assert_eq!(
        place_headers(&[content(1, 200.0, 213.0), content(2, 234.0, 900.0)], ROOM),
        [header(1, 190.0), header(2, 234.0)]
    );
}

#[test]
fn a_pinned_header_is_pushed_up_by_the_next_one_that_itself_gave_way() {
    assert_eq!(
        place_headers(
            &[
                content(1, -400.0, 98.0),
                content(2, 100.0, 113.0),
                content(3, 121.0, 134.0)
            ],
            ROOM
        ),
        [header(1, 33.0), header(2, 77.0), header(3, 121.0)]
    );
}

#[test]
fn a_header_is_placed_until_all_of_it_is_past_the_bottom() {
    assert_eq!(
        place_headers(&[content(1, 599.0, 900.0)], ROOM),
        [header(1, 599.0)]
    );
    assert_eq!(place_headers(&[content(1, 600.0, 900.0)], ROOM), []);
}

#[test]
fn a_header_is_placed_until_all_of_it_is_past_the_cut_at_the_top() {
    assert_eq!(
        place_headers(&[content(1, -900.0, 55.0)], ROOM),
        [header(1, 11.0)]
    );
    assert_eq!(place_headers(&[content(1, -900.0, 54.0)], ROOM), []);
    assert_eq!(
        place_headers(&[content(1, -900.0, 1.0)], ROOM_ON_A_PHONE),
        [header(1, -43.0)]
    );
    assert_eq!(
        place_headers(&[content(1, -900.0, 0.0)], ROOM_ON_A_PHONE),
        []
    );
}
