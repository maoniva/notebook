use notebook_view::{LaidOutRun, NotebookView, ViewportAnchor};

use crate::block_tops::{NOTE_VIEW_MARGINS, block, entry, laid_out, note, tops};

fn first_note_estimated_too_tall() -> NotebookView {
    let mut view = NotebookView::new(
        vec![entry(note(1), 4, 2000), entry(note(2), 1, 26)],
        NOTE_VIEW_MARGINS,
        300,
    );
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(1), block(3), 26),
            laid_out(note(1), block(4), 26),
            laid_out(note(2), block(5), 26),
        ],
        reaches_start: false,
        reaches_end: true,
    });
    view.scroll_to(1788);
    view
}

fn lay_out_every_block(view: &mut NotebookView) {
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(1), block(2), 26),
            laid_out(note(1), block(3), 26),
            laid_out(note(1), block(4), 26),
            laid_out(note(2), block(5), 26),
        ],
        reaches_start: true,
        reaches_end: true,
    });
}

#[test]
fn blocks_above_shorter_than_their_estimate_leave_blank_paper_above_the_first_note() {
    let mut view = first_note_estimated_too_tall();
    assert_eq!(
        (view.viewport_offset(), tops(view.laid_out_blocks())),
        (1788, vec![1988, 2014, 2198])
    );

    lay_out_every_block(&mut view);

    assert_eq!(view.viewport_offset(), 0);
    assert_eq!(view.paper_above_first_note(), 62);
    assert_eq!(tops(view.laid_out_blocks()), [148, 174, 200, 226, 480]);
    assert_eq!(view.notebook_height(), 663);
    assert_eq!(
        view.viewport_anchor(),
        Some(ViewportAnchor {
            block: block(1),
            distance_below_viewport_top: 148,
        })
    );
}

#[test]
fn scrolling_up_over_blank_paper_moves_nothing() {
    let mut view = first_note_estimated_too_tall();
    lay_out_every_block(&mut view);

    let scrolled_before = view.scrolled_distance();
    view.scroll_by(-50);
    assert_eq!(view.scrolled_distance(), scrolled_before);

    assert_eq!(view.viewport_offset(), 0);
    assert_eq!(tops(view.laid_out_blocks()), [148, 174, 200, 226, 480]);
}

#[test]
fn scrolling_down_puts_the_blank_paper_right_as_it_leaves_the_viewport() {
    let mut view = first_note_estimated_too_tall();
    lay_out_every_block(&mut view);

    let scrolled_before = view.scrolled_distance();
    view.scroll_by(40);
    assert_eq!(view.scrolled_distance() - scrolled_before, 40);
    assert_eq!(view.viewport_offset(), 0);
    assert_eq!(view.paper_above_first_note(), 22);
    assert_eq!(tops(view.laid_out_blocks()), [108, 134, 160, 186, 440]);

    view.scroll_by(60);
    assert_eq!(view.scrolled_distance() - scrolled_before, 100);
    assert_eq!(view.viewport_offset(), 38);
    assert_eq!(view.paper_above_first_note(), 0);
    assert_eq!(tops(view.laid_out_blocks()), [86, 112, 138, 164, 418]);

    view.scroll_by(-38);
    assert_eq!(tops(&view.blocks_in_viewport()), [86, 112, 138, 164]);
}

#[test]
fn blocks_above_taller_than_their_estimate_leave_the_viewport_offset_when_no_block_is_on_screen() {
    let mut view = NotebookView::new(
        vec![entry(note(1), 4, 52), entry(note(2), 2, 52)],
        NOTE_VIEW_MARGINS,
        300,
    );
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(2), block(5), 26),
            laid_out(note(2), block(6), 26),
        ],
        reaches_start: false,
        reaches_end: true,
    });
    view.scroll_to_end();
    view.scroll_to(0);
    assert_eq!(tops(view.laid_out_blocks()), [408, 434]);

    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(1), block(1), 60),
            laid_out(note(1), block(2), 60),
            laid_out(note(1), block(3), 60),
            laid_out(note(1), block(4), 60),
            laid_out(note(2), block(5), 26),
            laid_out(note(2), block(6), 26),
        ],
        reaches_start: true,
        reaches_end: true,
    });

    assert_eq!(view.viewport_offset(), 0);
    assert_eq!(view.paper_above_first_note(), 0);
    assert_eq!(tops(view.laid_out_blocks()), [40, 100, 160, 220, 428, 454]);
}

#[test]
fn a_viewport_anchor_below_the_viewport_is_not_kept_and_leaves_no_blank_paper() {
    let mut view = first_note_estimated_too_tall();
    view.scroll_to(1638);
    assert_eq!(
        view.viewport_anchor(),
        Some(ViewportAnchor {
            block: block(3),
            distance_below_viewport_top: 350,
        })
    );

    lay_out_every_block(&mut view);

    assert_eq!(view.viewport_offset(), 301);
    assert_eq!(view.paper_above_first_note(), 0);
    assert_eq!(tops(view.laid_out_blocks()), [86, 112, 138, 164, 418]);
}

#[test]
fn scrolling_to_the_start_takes_the_blank_paper_away_and_counts_what_it_moved() {
    let mut view = first_note_estimated_too_tall();
    lay_out_every_block(&mut view);
    view.scroll_by(40);
    let scrolled_before = view.scrolled_distance();

    view.scroll_to_start();

    assert_eq!(view.viewport_offset(), 0);
    assert_eq!(view.paper_above_first_note(), 0);
    assert_eq!(tops(view.laid_out_blocks()), [86, 112, 138, 164, 418]);
    assert_eq!(view.scrolled_distance() - scrolled_before, 22);
}
