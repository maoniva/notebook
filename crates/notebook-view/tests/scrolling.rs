use notebook_view::{LaidOutRun, NotebookView, ViewportAnchor};

use crate::block_tops::{NOTE_VIEW_MARGINS, block, entry, laid_out, note, tops};

fn one_long_note() -> NotebookView {
    let mut view = NotebookView::new(vec![entry(note(1), 20, 520)], NOTE_VIEW_MARGINS, 300);
    view.set_laid_out_run(LaidOutRun {
        blocks: (1..=20)
            .map(|number| laid_out(note(1), block(number), 26))
            .collect(),
        reaches_start: true,
        reaches_end: true,
    });
    view
}

#[test]
fn a_view_opens_at_the_top_and_scrolling_moves_the_viewport_offset() {
    let mut view = one_long_note();
    assert_eq!(view.viewport_offset(), 0);

    view.scroll_by(100);

    assert_eq!(view.viewport_offset(), 100);
    assert_eq!(
        tops(&view.blocks_in_viewport()),
        [92, 118, 144, 170, 196, 222, 248, 274, 300, 326, 352, 378]
    );
}

#[test]
fn the_viewport_anchor_is_the_block_at_the_viewport_top() {
    let mut view = one_long_note();

    view.scroll_by(100);

    assert_eq!(
        view.viewport_anchor(),
        Some(ViewportAnchor {
            block: block(3),
            distance_below_viewport_top: -8,
        })
    );
}

#[test]
fn scrolling_stops_at_either_end_of_the_notebook_view() {
    let mut view = one_long_note();

    view.scroll_by(-50);
    assert_eq!(view.viewport_offset(), 0);
    view.scroll_by(10_000);
    assert_eq!(view.viewport_offset(), 300);
}

#[test]
fn scrolling_to_the_end_shows_the_last_block_above_its_bottom_margin() {
    let mut view = one_long_note();

    view.scroll_to_end();

    assert_eq!(view.viewport_offset(), 300);
    assert_eq!(
        view.blocks_in_viewport()
            .last()
            .map(|placed| placed.block_top),
        Some(534)
    );
}

#[test]
fn a_viewport_anchor_set_from_outside_places_the_viewport() {
    let mut view = one_long_note();

    view.set_viewport_anchor(ViewportAnchor {
        block: block(11),
        distance_below_viewport_top: 30,
    });

    assert_eq!(view.viewport_offset(), 270);
}

#[test]
fn heights_found_above_the_viewport_leave_what_is_on_screen_where_it_was() {
    let mut view = NotebookView::new(
        vec![entry(note(1), 3, 400), entry(note(2), 1, 26)],
        NOTE_VIEW_MARGINS,
        300,
    );
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![laid_out(note(2), block(4), 26)],
        reaches_start: false,
        reaches_end: true,
    });
    view.scroll_to_end();
    assert_eq!(
        (view.viewport_offset(), tops(view.laid_out_blocks())),
        (481, vec![598])
    );

    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(1), block(2), 26),
            laid_out(note(1), block(3), 26),
            laid_out(note(2), block(4), 26),
        ],
        reaches_start: true,
        reaches_end: true,
    });

    assert_eq!(view.viewport_offset(), 301);
    assert_eq!(tops(view.laid_out_blocks()), [96, 122, 148, 418]);
}

#[test]
fn a_note_laid_out_whole_keeps_its_exact_height_after_its_blocks_leave() {
    let mut view = NotebookView::new(
        vec![entry(note(1), 2, 400), entry(note(2), 1, 26)],
        NOTE_VIEW_MARGINS,
        300,
    );
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(1), block(2), 26),
            laid_out(note(2), block(3), 26),
        ],
        reaches_start: true,
        reaches_end: true,
    });

    view.set_laid_out_run(LaidOutRun {
        blocks: vec![laid_out(note(2), block(3), 26)],
        reaches_start: false,
        reaches_end: true,
    });

    assert_eq!(view.notes()[0].exact_height, Some(52));
    assert_eq!(tops(view.laid_out_blocks()), [418]);
}
