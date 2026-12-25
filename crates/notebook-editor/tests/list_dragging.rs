use std::time::Duration;

use geometry::{Point, Vector};
use host_contract::HostTime;
use notebook_editing::LoadedRun;
use notebook_editor::{
    Action, ListDragFrame, ListDragLift, ListDragMove, ListDragPress, ListDragRelease,
    ListDragScene, ListDragging, MovedBlock,
};
use notebook_model::{BlockId, Indent, Kind, NoteBlock};
use notebook_view::{
    LaidOutBlock, LaidOutRun, NoteEntry, NoteSpacing, NoteViewMargins, NotebookView,
};

use crate::list_drag_place::{bullets, id, list_items};

const BLOCK_HEIGHT: u32 = 34;

fn view_of(blocks: &[NoteBlock]) -> NotebookView {
    let note = blocks[0].note;
    let mut view = NotebookView::new(
        vec![NoteEntry {
            id: note,
            block_count: 3,
            exact_height: Some(3 * BLOCK_HEIGHT),
            estimated_height: 3 * BLOCK_HEIGHT,
        }],
        NoteViewMargins {
            top_margin: 0,
            bottom_margin: 0,
            separator_height: 1,
            room_above_short_note_percent: 0,
            spacing: NoteSpacing::WIDEST,
        },
        600,
    );
    view.set_laid_out_run(LaidOutRun {
        blocks: blocks
            .iter()
            .map(|note_block| LaidOutBlock {
                note,
                block: note_block.block.id(),
                height: BLOCK_HEIGHT,
            })
            .collect(),
        reaches_start: true,
        reaches_end: true,
    });
    view
}

const fn at(millis: u64) -> HostTime {
    HostTime(Duration::from_millis(millis))
}

const fn moved(block: BlockId, y: f32) -> MovedBlock {
    MovedBlock {
        block,
        moved_by: Vector::new(0.0, y),
    }
}

struct ListDragOutcome {
    frames: Vec<ListDragFrame>,
    moves: Vec<ListDragMove>,
    release: ListDragRelease,
}

fn drag_first_item(blocks: &[NoteBlock], down: f32, reduces_motion: bool) -> ListDragOutcome {
    let mut view = view_of(blocks);
    let top = view.laid_out_blocks()[0].block_top;
    let press_y = f32::from(u16::try_from(top).expect("a small block top")) + 13.0;
    let mut dragging = ListDragging::default();
    dragging.reduce_motion(reduces_motion);
    dragging.press(
        ListDragPress {
            item: id(1),
            at: Point::new(16.0, press_y),
            lift: ListDragLift::ByMoving,
        },
        &view,
    );
    let run = LoadedRun {
        blocks,
        reaches_start: true,
        reaches_end: true,
    };
    let mut scene = ListDragScene {
        run,
        view: &mut view,
        indent_step: 28,
    };
    let mut moves = Vec::new();
    if down > 0.0 {
        moves.push(dragging.move_pointer(Point::new(16.0, press_y + down), &mut scene, at(0)));
        moves.push(dragging.move_pointer(Point::new(16.0, press_y + down), &mut scene, at(0)));
    }
    let lifted = dragging.frame(&mut view, at(0));
    let release = dragging.release(&view, run, at(0));
    let settling = dragging.frame(&mut view, at(0));
    ListDragOutcome {
        frames: vec![lifted, settling],
        moves,
        release,
    }
}

fn drag_first_item_down(reduces_motion: bool) -> (Vec<ListDragFrame>, ListDragRelease) {
    let outcome = drag_first_item(&bullets(&[0, 0, 0]), 48.0, reduces_motion);
    (outcome.frames, outcome.release)
}

#[test]
fn the_blocks_of_the_list_slide_to_open_the_gap_and_the_lifted_item_follows_the_pointer() {
    let (frames, _) = drag_first_item_down(false);
    assert_eq!(frames[0].moved, [moved(id(1), 48.0)]);
    assert_eq!(frames[0].lifted_item, Some(id(1)));
    assert!(frames[0].goes_on);
}

#[test]
fn with_reduced_motion_the_blocks_go_to_their_places_at_once() {
    let (frames, release) = drag_first_item_down(true);
    assert_eq!(frames[0].moved, [moved(id(2), -34.0), moved(id(1), 48.0)]);
    assert!(!frames[0].goes_on);
    assert_eq!(
        release,
        ListDragRelease::Acts(Action::DropListItem {
            gap: 1,
            indent: Indent::new(0).expect("an indent"),
        })
    );
    assert_eq!(frames[1], ListDragFrame::default());
}

#[test]
fn moving_past_the_threshold_lifts_the_item_once() {
    let outcome = drag_first_item(&bullets(&[0, 0, 0]), 48.0, false);

    assert_eq!(
        outcome.moves,
        [
            ListDragMove::Lifted(Action::LiftListItem(id(1))),
            ListDragMove::Taken
        ]
    );
}

#[test]
fn a_click_on_a_checkbox_list_marker_checks_it_and_on_another_list_marker_places_the_caret() {
    let checkboxes = list_items(Kind::Checkbox { checked: false }, &[0, 0, 0]);

    let on_checkbox = drag_first_item(&checkboxes, 0.0, false).release;
    let on_bullet = drag_first_item(&bullets(&[0, 0, 0]), 0.0, false).release;

    assert_eq!(
        [on_checkbox, on_bullet],
        [
            ListDragRelease::Acts(Action::ToggleCheckedAt(id(1))),
            ListDragRelease::ClickedMarker(id(1)),
        ]
    );
}
