use notebook_model::{Block, OrderKey, Time};
use notebook_store::{
    LaunchRequest, LaunchedNotebook, MeasuredEnvironment, NoteBlock, NoteHeight, Save,
    StorageAnswer, StorageRequest, ViewportAnchorToSave,
};

use crate::support::{
    Asker, CREATED, ENVIRONMENT, block_id, note_blocks, note_id, notebook_id, notebook_save,
};

fn save(asker: &mut Asker, save: Save) {
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

fn launch(asker: &mut Asker) -> LaunchedNotebook {
    let request = LaunchRequest {
        note_order: None,
        notebook: None,
        environment: ENVIRONMENT,
        blocks_before: 0,
        blocks_after: 1,
        now: Time::from_unix_millis(CREATED + 5000),
    };
    match asker.ask(StorageRequest::ReadAtLaunch(request)) {
        Ok(StorageAnswer::ReadAtLaunch(Some(notebook))) => *notebook,
        other => panic!("the launch read finds a notebook, not {other:?}"),
    }
}

fn heights_save() -> Save {
    Save {
        environment: Some(MeasuredEnvironment {
            environment: ENVIRONMENT,
            used_at: Time::from_unix_millis(CREATED + 6000),
        }),
        note_heights: vec![
            NoteHeight {
                note: note_id(0),
                height: 44,
            },
            NoteHeight {
                note: note_id(1),
                height: 66,
            },
        ],
        viewport_anchor: Some(ViewportAnchorToSave {
            notebook: notebook_id(),
            block: block_id(3),
            distance_below_viewport_top: 30,
            height_above_in_note: Some(22),
        }),
        ..Save::default()
    }
}

/// The saved height of each note, and the anchor's saved height above it in its note.
fn saved_heights(asker: &mut Asker) -> (Vec<Option<u32>>, Option<u32>) {
    let notebook = launch(asker);
    let note_heights = notebook.notes.iter().map(|note| note.height).collect();
    let anchor = notebook.viewport_anchor.expect("an anchor");
    (note_heights, anchor.height_above_in_note)
}

/// Two notes of two blocks, each note with its saved height and the anchor with its own.
fn measured_library() -> Asker {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(2, 2));
    save(&mut asker, heights_save());
    assert_eq!(saved_heights(&mut asker), (vec![Some(44), Some(66)], Some(22)));
    asker
}

fn moved_to_the_end_of_note_0(note_block: &NoteBlock) -> NoteBlock {
    let last_of_note_0 = notebook_save(2, 2).blocks[1].block.order_key().clone();
    let mut parts = note_block.block.clone().into_parts();
    parts.order_key = OrderKey::between(Some(&last_of_note_0), None);
    NoteBlock {
        note: note_id(0),
        block: Block::new(parts).expect("a block"),
    }
}

#[test]
fn a_changed_block_forgets_its_notes_saved_height_and_the_anchors() {
    let mut asker = measured_library();
    let changed = Save {
        blocks: note_blocks(0, &["changed"], 0),
        ..Save::default()
    };
    save(&mut asker, changed);
    assert_eq!(saved_heights(&mut asker), (vec![None, Some(66)], None));
}

#[test]
fn an_added_block_forgets_its_notes_saved_height_and_the_anchors() {
    let mut asker = measured_library();
    let mut added = note_blocks(1, &["", "", "added"], 2);
    let added = Save {
        blocks: vec![added.remove(2)],
        ..Save::default()
    };
    save(&mut asker, added);
    assert_eq!(saved_heights(&mut asker), (vec![Some(44), None], None));
}

#[test]
fn a_removed_block_forgets_its_notes_saved_height_and_the_anchors() {
    let mut asker = measured_library();
    let removed = Save {
        blocks_to_remove: vec![block_id(0)],
        ..Save::default()
    };
    save(&mut asker, removed);
    assert_eq!(saved_heights(&mut asker), (vec![None, Some(66)], None));
}

#[test]
fn a_block_moved_to_another_note_forgets_both_notes_saved_heights() {
    let mut asker = measured_library();
    let block_2 = &notebook_save(2, 2).blocks[2];
    let moved = Save {
        blocks: vec![moved_to_the_end_of_note_0(block_2)],
        ..Save::default()
    };
    save(&mut asker, moved);
    assert_eq!(saved_heights(&mut asker), (vec![None, None], None));
}
