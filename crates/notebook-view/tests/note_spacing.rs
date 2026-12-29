use notebook_view::{CoveredEnds, LaidOutRun, NoteSpacing, NotebookView, ViewportAnchor};

use crate::block_tops::{NOTE_VIEW_MARGINS, block, entry, laid_out, note, tops};

const LINE_OF_TWENTY_PIXELS: u32 = 200_000;

const fn spaced(share: u32) -> NoteSpacing {
    NoteSpacing {
        line_height: LINE_OF_TWENTY_PIXELS,
        share,
    }
}

const fn covered(top: u32, bottom: u32) -> CoveredEnds {
    CoveredEnds { top, bottom }
}

fn a_short_note_then_a_tall_one() -> NotebookView {
    a_short_note_then_one_of_height(500)
}

fn a_short_note_then_one_of_height(height: u32) -> NotebookView {
    let mut view = NotebookView::new(
        vec![entry(note(1), 1, 78), entry(note(2), 1, height)],
        NOTE_VIEW_MARGINS,
        300,
    );
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(1), block(1), 78),
            laid_out(note(2), block(2), height),
        ],
        reaches_start: true,
        reaches_end: true,
    });
    view
}

#[test]
fn every_margin_goes_evenly_from_its_widest_to_one_line() {
    let mut view = a_short_note_then_a_tall_one();
    assert_eq!(tops(view.laid_out_blocks()), [96, 341]);
    assert_eq!(view.note_separators(), [300]);
    assert_eq!(view.notebook_height(), 881);

    view.set_note_spacing(spaced(5000));
    assert_eq!(tops(view.laid_out_blocks()), [58, 240]);
    assert_eq!(view.note_separators(), [209]);
    assert_eq!(view.notebook_height(), 770);

    view.set_note_spacing(spaced(0));
    assert_eq!(tops(view.laid_out_blocks()), [20, 139]);
    assert_eq!(view.note_separators(), [118]);
    assert_eq!(view.notebook_height(), 659);

    view.set_note_spacing(spaced(10000));
    assert_eq!(tops(view.laid_out_blocks()), [96, 341]);
    assert_eq!(view.notebook_height(), 881);
}

#[test]
fn a_margin_is_rounded_once_from_a_line_that_is_no_whole_number_of_pixels() {
    let mut view = a_short_note_then_a_tall_one();

    view.set_note_spacing(NoteSpacing {
        line_height: 198_820,
        share: 6500,
    });

    assert_eq!(tops(view.laid_out_blocks()), [69, 270]);
}

#[test]
fn a_margin_just_under_half_a_pixel_is_not_rounded_up_on_the_way() {
    let mut view = a_short_note_then_a_tall_one();
    view.set_viewport_height(573);
    assert_eq!(tops(view.laid_out_blocks())[0], 206);
    view.set_note_spacing(NoteSpacing {
        line_height: 602_105,
        share: 500,
    });
    assert_eq!(tops(view.laid_out_blocks())[0], 67);

    view.set_note_spacing(NoteSpacing::WIDEST);
    view.set_viewport_height(583);
    assert_eq!(tops(view.laid_out_blocks())[0], 210);
    view.set_note_spacing(NoteSpacing {
        line_height: 152_941,
        share: 1500,
    });
    assert_eq!(tops(view.laid_out_blocks())[0], 44);
}

#[test]
fn the_viewport_anchor_keeps_its_place_as_the_note_spacing_changes() {
    let mut view = a_short_note_then_a_tall_one();
    view.scroll_to(400);

    view.set_note_spacing(spaced(0));

    assert_eq!(
        view.viewport_anchor(),
        Some(ViewportAnchor {
            block: block(2),
            distance_below_viewport_top: -59,
        })
    );
    assert_eq!(view.viewport_offset(), 198);
}

#[test]
fn a_changed_note_spacing_gives_up_every_held_margin() {
    let mut view = a_short_note_then_a_tall_one();
    view.hold_margins();
    view.change_note(note(1), 1, 0);

    view.set_note_spacing(spaced(0));

    assert_eq!(view.note_separators(), [118]);
}

#[test]
fn a_place_below_the_last_note_ends_its_note_view_or_lies_right_below_its_blocks() {
    let mut view = a_short_note_then_a_tall_one();
    view.set_room_below_last_note(30);
    assert_eq!(view.top_of_place_below_last_note(30), Some(851));

    view.set_note_spacing(spaced(0));

    assert_eq!(view.top_of_place_below_last_note(30), Some(639));
    assert_eq!(view.notebook_height(), 669);
}

#[test]
fn going_to_a_note_that_fits_with_its_margins_goes_to_its_note_views_top() {
    let view = a_short_note_then_one_of_height(100);

    assert_eq!(
        view.viewport_offset_at_note(note(2), covered(0, 0)),
        Some(301)
    );
    assert_eq!(
        view.viewport_offset_at_note(note(2), covered(30, 34)),
        Some(301)
    );
}

#[test]
fn going_to_a_note_taller_than_the_room_puts_its_first_line_just_below_the_covered_top() {
    let mut view = a_short_note_then_a_tall_one();
    assert_eq!(tops(view.laid_out_blocks()), [96, 341]);

    assert_eq!(
        view.viewport_offset_at_note(note(2), covered(0, 0)),
        Some(341)
    );
    assert_eq!(
        view.viewport_offset_at_note(note(2), covered(30, 34)),
        Some(311)
    );

    view.set_note_date_height(52);
    assert_eq!(
        view.viewport_offset_at_note(note(2), covered(30, 34)),
        Some(311)
    );
}

#[test]
fn going_to_a_note_whose_end_is_off_the_screen_goes_just_far_enough_to_show_it() {
    let view = a_short_note_then_one_of_height(230);
    assert_eq!(tops(view.laid_out_blocks()), [96, 341]);

    assert_eq!(
        view.viewport_offset_at_note(note(2), covered(30, 30)),
        Some(301)
    );
    assert_eq!(
        view.viewport_offset_at_note(note(2), covered(30, 34)),
        Some(305)
    );
    assert_eq!(
        view.viewport_offset_at_note(note(2), covered(30, 40)),
        Some(311)
    );
    assert_eq!(
        view.viewport_offset_at_note(note(2), covered(30, 41)),
        Some(311)
    );
}

#[test]
fn going_to_a_note_clears_the_covered_top_where_its_top_margin_is_shorter() {
    let mut view = a_short_note_then_one_of_height(100);
    view.set_note_spacing(spaced(0));
    assert_eq!(tops(view.laid_out_blocks()), [20, 139]);

    assert_eq!(
        view.viewport_offset_at_note(note(1), covered(30, 0)),
        Some(0)
    );
    assert_eq!(
        view.viewport_offset_at_note(note(2), covered(30, 0)),
        Some(109)
    );
    assert_eq!(
        view.viewport_offset_at_note(note(2), covered(0, 0)),
        Some(119)
    );
}

#[test]
fn going_to_a_note_clears_the_covered_top_for_its_note_date() {
    let mut view = a_short_note_then_one_of_height(100);
    view.set_note_date_height(52);
    view.set_note_spacing(spaced(0));

    assert_eq!(
        view.viewport_offset_at_note(note(2), covered(30, 0)),
        Some(161)
    );
}
