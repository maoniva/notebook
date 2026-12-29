use notebook_model::{BlockId, Id, NoteId, Time};
use notebook_view::{
    LaidOutBlock, LaidOutRun, NoteEntry, NoteSpacing, NoteViewMargins, NotebookView, PlacedBlock,
};

pub const NOTE_VIEW_MARGINS: NoteViewMargins = NoteViewMargins {
    top_margin: 40,
    bottom_margin: 40,
    separator_height: 1,
    room_above_short_note_percent: 40,
    spacing: NoteSpacing::WIDEST,
};

const LINE_OF_TWENTY_PIXELS: u32 = 200_000;

pub const fn spaced(share: u32) -> NoteSpacing {
    NoteSpacing {
        line_height: LINE_OF_TWENTY_PIXELS,
        share,
    }
}

pub fn note(number: u8) -> NoteId {
    NoteId::new(Id::new(Time::from_unix_millis(0), [number; 10]))
}

pub fn block(number: u8) -> BlockId {
    BlockId::new(Id::new(Time::from_unix_millis(1), [number; 10]))
}

pub const fn entry(id: NoteId, block_count: u64, estimated_height: u32) -> NoteEntry {
    NoteEntry {
        id,
        block_count,
        exact_height: None,
        estimated_height,
    }
}

pub const fn laid_out(note: NoteId, block: BlockId, height: u32) -> LaidOutBlock {
    LaidOutBlock {
        note,
        block,
        height,
    }
}

pub fn tops(blocks: &[PlacedBlock]) -> Vec<u64> {
    blocks.iter().map(|placed| placed.block_top).collect()
}

fn three_notes() -> NotebookView {
    let mut view = NotebookView::new(
        vec![
            entry(note(1), 2, 999),
            entry(note(2), 20, 500),
            entry(note(3), 1, 26),
        ],
        NOTE_VIEW_MARGINS,
        300,
    );
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(1), block(2), 52),
            laid_out(note(2), block(3), 26),
        ],
        reaches_start: true,
        reaches_end: false,
    });
    view
}

#[test]
fn blocks_sit_below_their_note_views_top_margin_one_after_another() {
    let view = three_notes();

    assert_eq!(tops(view.laid_out_blocks()), [96, 122, 341]);
    assert_eq!(view.notebook_height(), 1182);
}

#[test]
fn a_note_shorter_than_the_viewport_fills_it_with_more_space_below_than_above() {
    let view = three_notes();

    assert_eq!(view.note_separators(), [300, 881]);
}

#[test]
fn a_saved_note_height_counts_in_place_of_the_estimate() {
    let mut view = NotebookView::new(
        vec![
            NoteEntry {
                exact_height: Some(700),
                ..entry(note(1), 30, 999)
            },
            entry(note(2), 1, 26),
        ],
        NOTE_VIEW_MARGINS,
        300,
    );
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![laid_out(note(2), block(1), 26)],
        reaches_start: false,
        reaches_end: true,
    });

    assert_eq!(tops(view.laid_out_blocks()), [898]);
    assert_eq!(view.note_separators(), [780]);
}

#[test]
fn blocks_laid_out_at_the_end_of_a_note_sit_below_the_rest_of_its_estimate() {
    let mut view = NotebookView::new(vec![entry(note(1), 10, 400)], NOTE_VIEW_MARGINS, 300);
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(1), block(2), 26),
        ],
        reaches_start: false,
        reaches_end: true,
    });

    assert_eq!(tops(view.laid_out_blocks()), [388, 414]);
    assert_eq!(view.notebook_height(), 480);
}

#[test]
fn a_short_note_that_grows_takes_the_room_from_its_own_margins_so_the_notes_after_it_stay() {
    let mut view = NotebookView::new(
        vec![entry(note(1), 1, 26), entry(note(2), 1, 26)],
        NOTE_VIEW_MARGINS,
        300,
    );
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(2), block(2), 26),
        ],
        reaches_start: true,
        reaches_end: true,
    });
    view.scroll_to_end();
    assert_eq!(tops(view.laid_out_blocks()), [117, 418]);

    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(1), block(1), 100),
            laid_out(note(2), block(2), 26),
        ],
        reaches_start: true,
        reaches_end: true,
    });

    assert_eq!(tops(view.laid_out_blocks()), [88, 418]);
    assert_eq!(view.note_separators(), [300]);
    assert_eq!(view.viewport_offset(), 301);
}

#[test]
fn a_notebook_view_of_no_notes_has_no_height_and_no_viewport_anchor() {
    let view = NotebookView::new(Vec::new(), NOTE_VIEW_MARGINS, 300);

    assert_eq!(view.notebook_height(), 0);
    assert_eq!(view.note_separators(), [] as [u64; 0]);
    assert_eq!(view.viewport_anchor(), None);
}

#[test]
fn an_edit_in_a_partly_laid_out_note_changes_its_height_by_the_change_in_its_laid_out_blocks() {
    let mut view = three_notes();
    let notebook_height = view.notebook_height();
    let note_two = view.notes()[1];

    view.change_note(note(2), 21, 26);
    view.set_laid_out_run(LaidOutRun {
        blocks: vec![
            laid_out(note(1), block(1), 26),
            laid_out(note(1), block(2), 52),
            laid_out(note(2), block(3), 26),
            laid_out(note(2), block(4), 26),
        ],
        reaches_start: true,
        reaches_end: false,
    });

    assert_eq!(view.notebook_height(), notebook_height + 26);
    assert_eq!(
        view.notes()[1],
        NoteEntry {
            block_count: 21,
            estimated_height: 526,
            ..note_two
        }
    );
}

#[test]
fn a_note_s_content_lies_between_its_margins_and_only_notes_whose_content_overlaps_a_stretch_are_given()
 {
    let view = three_notes();
    let contents = |top: u64, bottom: u64| -> Vec<(NoteId, u64, u64)> {
        view.note_contents_overlapping(top, bottom)
            .iter()
            .map(|content| (content.note, content.top, content.bottom))
            .collect()
    };

    assert_eq!(
        contents(0, 2000),
        [
            (note(1), 96, 174),
            (note(2), 341, 841),
            (note(3), 999, 1025)
        ]
    );
    assert_eq!(contents(174, 999), [(note(2), 341, 841)]);
}
