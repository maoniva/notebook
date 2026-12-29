use notebook_model::NoteId;
use notebook_view::{LaidOutRun, NoteSpacing, NotebookView};

use crate::block_tops::{NOTE_VIEW_MARGINS, block, entry, laid_out, note};

const VIEWPORT_HEIGHT: u32 = 300;

fn notebook_of_notes(heights: &[u32], share: u32) -> NotebookView {
    let numbered = || (1..).zip(heights.iter().copied());
    let mut view = NotebookView::new(
        numbered()
            .map(|(number, height)| entry(note(number), 1, height))
            .collect(),
        NOTE_VIEW_MARGINS,
        VIEWPORT_HEIGHT,
    );
    view.set_laid_out_run(LaidOutRun {
        blocks: numbered()
            .map(|(number, height)| laid_out(note(number), block(number), height))
            .collect(),
        reaches_start: true,
        reaches_end: true,
    });
    view.set_note_spacing(NoteSpacing {
        line_height: 200_000,
        share,
    });
    view
}

fn notes_read_scrolling_up_from_the_end(view: &mut NotebookView) -> Vec<NoteId> {
    view.scroll_to_end();
    let mut read: Vec<NoteId> = view.note_being_read().into_iter().collect();
    while view.viewport_offset() > 0 {
        view.scroll_by(-1);
        read.extend(view.note_being_read());
    }
    read.dedup();
    read
}

#[test]
fn scrolling_up_from_the_end_reads_every_note_in_turn_at_every_note_spacing() {
    let every_note_from_the_last = [6, 5, 4, 3, 2, 1].map(note);
    for share in [0, 5000, 10000] {
        for last_note_height in [20, 200, 900] {
            let mut view = notebook_of_notes(&[20, 40, 20, 20, 20, last_note_height], share);
            assert_eq!(
                notes_read_scrolling_up_from_the_end(&mut view),
                every_note_from_the_last,
                "at a note spacing of {share} with a last note {last_note_height} tall"
            );
        }
    }
}

#[test]
fn a_note_that_can_reach_the_viewport_top_is_read_until_its_text_has_left_it() {
    let mut view = notebook_of_notes(&[400, 900], 0);
    view.scroll_to(419);
    assert_eq!(view.note_being_read(), Some(note(1)));
    view.scroll_to(420);
    assert_eq!(view.note_being_read(), Some(note(2)));
}

#[test]
fn the_last_note_is_read_where_the_whole_notebook_shows() {
    let view = notebook_of_notes(&[20, 20], 0);
    assert_eq!(view.note_being_read(), Some(note(2)));
}

#[test]
fn no_note_is_read_in_a_notebook_view_of_none() {
    assert_eq!(notebook_of_notes(&[], 0).note_being_read(), None);
}
