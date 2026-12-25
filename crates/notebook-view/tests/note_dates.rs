use notebook_view::{LaidOutRun, NotebookView, ViewportAnchor};

use crate::block_tops::{NOTE_VIEW_MARGINS, block, entry, laid_out, note, tops};

const NOTE_DATE_HEIGHT: u32 = 50;

fn two_notes_with_dates() -> NotebookView {
    let mut view = NotebookView::new(
        vec![entry(note(1), 2, 400), entry(note(2), 20, 600)],
        NOTE_VIEW_MARGINS,
        300,
    );
    view.set_note_date_height(NOTE_DATE_HEIGHT);
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(1), block(1), 100),
            laid_out(note(1), block(2), 200),
            laid_out(note(2), block(3), 26),
        ],
        reaches_start: true,
        reaches_end: false,
    });
    view
}

#[test]
fn a_note_date_lies_between_the_top_margin_and_the_first_block_and_is_part_of_the_note_height() {
    let view = two_notes_with_dates();

    assert_eq!(view.note_dates_in_viewport(), [(note(1), 40)]);
    assert_eq!(tops(view.laid_out_blocks()), [90, 190, 521]);
    assert_eq!(view.notes()[0].exact_height, Some(350));
    assert_eq!(view.notebook_height(), 430 + 1 + 680);
}

#[test]
fn a_note_date_leaves_a_short_note_that_much_less_room() {
    let mut view = NotebookView::new(vec![entry(note(1), 1, 100)], NOTE_VIEW_MARGINS, 300);
    view.set_note_date_height(NOTE_DATE_HEIGHT);

    assert_eq!(view.note_dates_in_viewport(), [(note(1), 88)]);
    assert_eq!(view.notebook_height(), 300);
}

#[test]
fn a_note_date_is_in_the_viewport_until_its_first_block_reaches_the_top() {
    let mut view = two_notes_with_dates();

    view.scroll_to(89);
    assert_eq!(view.note_dates_in_viewport(), [(note(1), 40)]);
    view.scroll_to(90);
    assert_eq!(view.note_dates_in_viewport(), []);
    view.scroll_to(171);
    assert_eq!(view.note_dates_in_viewport(), []);
    view.scroll_to(172);
    assert_eq!(view.note_dates_in_viewport(), [(note(2), 471)]);
}

#[test]
fn the_stretch_of_whole_parts_stays_until_another_block_date_or_separator_shows() {
    let mut view = two_notes_with_dates();
    let mut stretch_at = |viewport_offset| {
        view.scroll_to(viewport_offset);
        view.stretch_of_whole_parts()
    };

    assert_eq!(
        stretch_at(0),
        0..390,
        "from the start to the second block's end"
    );
    assert_eq!(stretch_at(50), 40..390, "from the note date's top");
    assert_eq!(stretch_at(100), 90..430, "on to the note separator");
    assert_eq!(stretch_at(110), 90..430);
    assert_eq!(
        stretch_at(130),
        90..471,
        "the separator on the viewport's bottom, which a scroller's fraction of a pixel shows"
    );
    assert_eq!(
        stretch_at(131),
        90..471,
        "past the separator to the next note date"
    );
    assert_eq!(stretch_at(172), 90..521, "to the end of the note date");
}

#[test]
fn a_stretch_with_no_part_beyond_ends_at_most_a_viewport_height_past_the_viewport() {
    let mut view = two_notes_with_dates();
    view.scroll_to(400);
    assert_eq!(view.stretch_of_whole_parts(), 390..1000);

    view.scroll_to(811);
    assert_eq!(view.stretch_of_whole_parts(), 547..1111);
}

#[test]
fn an_edit_and_a_note_put_in_keep_the_note_dates_height() {
    let mut view = two_notes_with_dates();

    view.change_note(note(1), 2, 30);
    assert_eq!(view.notes()[0].exact_height, Some(350));
    view.insert_note(1, note(3));
    view.change_note(note(3), 1, 26);
    assert_eq!(view.notes()[1].estimated_height, 76);
}

#[test]
fn a_run_that_starts_inside_a_note_keeps_its_blocks_below_the_note_date() {
    let mut view = NotebookView::new(vec![entry(note(1), 20, 2050)], NOTE_VIEW_MARGINS, 300);
    view.set_note_date_height(NOTE_DATE_HEIGHT);

    let place = view
        .estimated_place(1090)
        .expect("the view holds a note there");
    assert_eq!(
        (place.order, place.top_in_note, place.block_top),
        (10, 1000, 1090)
    );
    view.set_laid_out_run_at(
        LaidOutRun {
            blocks: vec![laid_out(note(1), block(11), 100)],
            reaches_start: false,
            reaches_end: false,
        },
        block(11),
        place.top_in_note,
    );
    assert_eq!(tops(view.laid_out_blocks()), [1090]);

    view.set_viewport_anchor(ViewportAnchor {
        block: block(11),
        distance_below_viewport_top: 20,
    });
    assert_eq!(view.viewport_offset(), 1070);
}
