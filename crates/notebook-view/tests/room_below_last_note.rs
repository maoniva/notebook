use notebook_view::NotebookView;

use crate::block_tops::{NOTE_VIEW_MARGINS, entry, note};

#[test]
fn room_no_taller_than_the_last_bottom_margin_lies_in_it() {
    let mut view = NotebookView::new(vec![entry(note(1), 20, 500)], NOTE_VIEW_MARGINS, 300);

    view.set_room_below_last_note(40);

    assert_eq!(view.notebook_height(), 580);
}

#[test]
fn room_taller_than_the_last_bottom_margin_makes_the_notebook_view_go_on_below_it() {
    let mut view = NotebookView::new(vec![entry(note(1), 20, 500)], NOTE_VIEW_MARGINS, 300);
    view.scroll_to_end();

    view.set_room_below_last_note(64);
    view.scroll_to_end();

    assert_eq!(view.notebook_height(), 604);
    assert_eq!(view.viewport_offset(), 304);
}

#[test]
fn a_short_last_note_keeps_the_room_in_its_tall_bottom_margin() {
    let mut view = NotebookView::new(
        vec![entry(note(1), 1, 26), entry(note(2), 1, 26)],
        NOTE_VIEW_MARGINS,
        300,
    );

    view.set_room_below_last_note(100);

    assert_eq!(view.notebook_height(), 601);
}

#[test]
fn the_last_note_view_ends_above_room_taller_than_its_bottom_margin() {
    let mut view = NotebookView::new(vec![entry(note(1), 20, 500)], NOTE_VIEW_MARGINS, 300);

    view.set_room_below_last_note(64);

    assert_eq!(view.last_note_view_bottom(), 580);
}

#[test]
fn the_last_note_view_ends_at_the_end_of_the_notebook_view_with_no_room_below_it() {
    let view = NotebookView::new(
        vec![entry(note(1), 1, 26), entry(note(2), 1, 26)],
        NOTE_VIEW_MARGINS,
        300,
    );

    assert_eq!(view.last_note_view_bottom(), 601);
    assert_eq!(view.notebook_height(), 601);
}
