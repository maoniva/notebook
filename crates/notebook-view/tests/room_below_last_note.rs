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
fn less_room_that_keeps_the_viewport_leaves_the_notebook_view_going_on_past_its_end_until_that_is_taken_away()
 {
    let mut view = NotebookView::new(vec![entry(note(1), 20, 500)], NOTE_VIEW_MARGINS, 300);
    view.set_room_below_last_note(100);
    view.scroll_to_end();
    assert_eq!(view.viewport_offset(), 340);

    assert_eq!(view.set_room_below_last_note_keeping_viewport(0), 60);
    assert_eq!(view.viewport_offset(), 340);
    assert_eq!(view.notebook_height(), 640);

    view.set_room_past_end(25);
    assert_eq!(view.viewport_offset(), 305);

    view.set_room_past_end(0);
    assert_eq!(view.viewport_offset(), 280);
    assert_eq!(view.notebook_height(), 580);
}

#[test]
fn less_room_leaves_no_room_past_the_end_when_the_viewport_is_above_it() {
    let mut view = NotebookView::new(vec![entry(note(1), 20, 500)], NOTE_VIEW_MARGINS, 300);
    view.set_room_below_last_note(100);
    view.scroll_to(200);

    assert_eq!(view.set_room_below_last_note_keeping_viewport(0), 0);
    assert_eq!(view.viewport_offset(), 200);
    assert_eq!(view.notebook_height(), 580);
}
