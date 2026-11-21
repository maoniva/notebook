use notebook_view::{EstimatedPlace, LaidOutRun, NotebookView};

use crate::block_tops::{NOTE_VIEW_MARGINS, block, entry, laid_out, note, tops};

fn two_long_notes() -> NotebookView {
    let mut view = NotebookView::new(
        vec![entry(note(1), 10, 1000), entry(note(2), 100, 2600)],
        NOTE_VIEW_MARGINS,
        300,
    );
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![laid_out(note(1), block(1), 26)],
        reaches_start: true,
        reaches_end: false,
    });
    view
}

fn run_in_the_middle_of_note_2() -> LaidOutRun {
    LaidOutRun {
        blocks: vec![
            laid_out(note(2), block(21), 26),
            laid_out(note(2), block(22), 26),
            laid_out(note(2), block(23), 26),
            laid_out(note(2), block(24), 26),
        ],
        reaches_start: false,
        reaches_end: false,
    }
}

#[test]
fn a_place_far_from_the_laid_out_blocks_is_estimated_from_the_note_heights() {
    let view = two_long_notes();

    assert_eq!(
        view.estimated_place(2421),
        Some(EstimatedPlace {
            note: note(2),
            order: 50,
            top_in_note: 1300,
            block_top: 2421,
        })
    );
    assert_eq!(
        view.estimated_place(20),
        Some(EstimatedPlace {
            note: note(1),
            order: 0,
            top_in_note: 0,
            block_top: 40,
        })
    );
    assert_eq!(
        view.estimated_place(9000),
        Some(EstimatedPlace {
            note: note(2),
            order: 99,
            top_in_note: 2574,
            block_top: 3695,
        })
    );
}

#[test]
fn a_run_read_at_a_place_puts_its_block_where_the_estimate_put_the_place() {
    let mut view = two_long_notes();
    view.scroll_to(2421);

    view.set_laid_out_run_at(run_in_the_middle_of_note_2(), block(22), 1300);

    assert_eq!(view.viewport_offset(), 2421);
    assert_eq!(tops(view.laid_out_blocks()), [2395, 2421, 2447, 2473]);
    assert_eq!(view.notebook_height(), 3761);
}

#[test]
fn blocks_read_above_a_run_inside_a_note_leave_the_run_where_it_is() {
    let mut view = two_long_notes();
    view.scroll_to(2421);
    view.set_laid_out_run_at(run_in_the_middle_of_note_2(), block(22), 1300);
    let mut run = run_in_the_middle_of_note_2();
    run.blocks.splice(
        ..0,
        [
            laid_out(note(2), block(19), 50),
            laid_out(note(2), block(20), 10),
        ],
    );

    view.set_laid_out_run(run);

    assert_eq!(view.viewport_offset(), 2421);
    assert_eq!(
        tops(view.laid_out_blocks()),
        [2335, 2385, 2395, 2421, 2447, 2473]
    );
    assert_eq!(view.notebook_height(), 3761);
}

#[test]
fn blocks_let_go_of_above_a_run_inside_a_note_leave_the_run_where_it_is() {
    let mut view = two_long_notes();
    view.scroll_to(2421);
    view.set_laid_out_run_at(run_in_the_middle_of_note_2(), block(22), 1300);
    let mut run = run_in_the_middle_of_note_2();
    run.blocks.remove(0);

    view.set_laid_out_run(run);

    assert_eq!(tops(view.laid_out_blocks()), [2421, 2447, 2473]);
    assert_eq!(view.notebook_height(), 3761);
}

#[test]
fn reaching_the_start_of_the_note_moves_what_is_on_screen_by_the_change_in_the_notebook_height() {
    let mut view = two_long_notes();
    view.scroll_to(2421);
    view.set_laid_out_run_at(run_in_the_middle_of_note_2(), block(22), 1300);
    let mut run = run_in_the_middle_of_note_2();
    run.blocks.splice(
        ..0,
        [
            laid_out(note(1), block(10), 26),
            laid_out(note(2), block(18), 26),
            laid_out(note(2), block(19), 26),
            laid_out(note(2), block(20), 26),
        ],
    );

    view.set_laid_out_run(run);

    assert_eq!(view.notebook_height(), 2565);
    assert_eq!(view.viewport_offset(), 1225);
    assert_eq!(
        tops(view.laid_out_blocks()),
        [1014, 1121, 1147, 1173, 1199, 1225, 1251, 1277]
    );
}

#[test]
fn a_place_read_again_puts_its_blocks_where_they_were_before() {
    let mut view = two_long_notes();
    view.scroll_to(2421);
    view.set_laid_out_run_at(run_in_the_middle_of_note_2(), block(22), 1300);
    view.scroll_to(100);
    view.set_laid_out_run_at(
        LaidOutRun {
            blocks: vec![laid_out(note(1), block(1), 26)],
            reaches_start: true,
            reaches_end: false,
        },
        block(1),
        0,
    );
    view.scroll_to(2430);

    view.set_laid_out_run_at(run_in_the_middle_of_note_2(), block(23), 1352);

    assert_eq!(tops(view.laid_out_blocks()), [2395, 2421, 2447, 2473]);
}
