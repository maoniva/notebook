use notebook_model::{Block, NoteOrder, OrderKey, Time};
use notebook_store::{
    LaunchPlace, LaunchRequest, LaunchedNotebook, MeasuredEnvironment, NoteBlock, NoteHeight, Save,
    StorageAnswer, StorageRequest, ViewportAnchorToSave,
};

use rusqlite::{Connection, StatementStatus};

use crate::support::{
    Asker, CREATED, ENVIRONMENT, block_id, new_library, note_blocks, note_id, note_to_put,
    notebook_id, notebook_save,
};

fn save(asker: &mut Asker, save: Save) {
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

fn launch(asker: &mut Asker) -> LaunchedNotebook {
    launch_in(asker, None)
}

fn launch_in(asker: &mut Asker, note_order: Option<NoteOrder>) -> LaunchedNotebook {
    let request = LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        note_order,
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
pub fn saved_heights(asker: &mut Asker) -> (Vec<Option<u32>>, Option<u32>) {
    let notebook = launch(asker);
    let note_heights = notebook.notes.iter().map(|note| note.height).collect();
    let anchor = notebook.viewport_anchor.expect("an anchor");
    (note_heights, anchor.height_above_in_note)
}

fn measured_library() -> Asker {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(2, 2));
    save(&mut asker, heights_save());
    assert_eq!(
        saved_heights(&mut asker),
        (vec![Some(44), Some(66)], Some(22))
    );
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

fn note_numbers_and_heights(notebook: &LaunchedNotebook) -> Vec<(u32, Option<u32>)> {
    notebook
        .notes
        .iter()
        .map(|note| {
            let number = (0..2)
                .find(|number| note_id(*number) == note.id)
                .expect("a note");
            (number, note.height)
        })
        .collect()
}

#[test]
fn a_note_moved_in_the_modified_order_keeps_its_saved_height() {
    let mut asker = measured_library();
    let mut put = note_to_put(0);
    put.modified = Time::from_unix_millis(CREATED + 4000);
    save(
        &mut asker,
        Save {
            notes: vec![put],
            ..Save::default()
        },
    );
    let notebook = launch_in(&mut asker, Some(NoteOrder::Modified));
    assert_eq!(
        note_numbers_and_heights(&notebook),
        [(1, Some(66)), (0, Some(44))]
    );
}

#[test]
fn a_note_moved_in_the_written_order_keeps_its_saved_height() {
    let mut asker = measured_library();
    let mut put = note_to_put(0);
    put.written = Some(30_000);
    save(
        &mut asker,
        Save {
            notes: vec![put],
            ..Save::default()
        },
    );
    let notebook = launch_in(&mut asker, Some(NoteOrder::Written));
    assert_eq!(
        note_numbers_and_heights(&notebook),
        [(1, Some(66)), (0, Some(44))]
    );
}

const FORGETTING_STEPS: i32 = 109;
const LOOKING_STEPS: i32 = 39;

fn steps_to_change_a_block(connection: &Connection, text: &str) -> i32 {
    let mut statement = connection
        .prepare(
            "UPDATE blocks SET text = ?1 \
             WHERE block_row = (SELECT min(block_row) FROM blocks)",
        )
        .expect("prepared");
    assert_eq!(statement.execute([text]).expect("the block changes"), 1);
    statement.get_status(StatementStatus::VmStep)
}

#[test]
fn a_changed_block_does_the_work_of_forgetting_only_while_a_saved_height_is_there_to_forget() {
    let library = new_library();
    let mut asker = Asker::open(&library);
    save(&mut asker, notebook_save(2, 2));
    save(&mut asker, heights_save());
    asker.close();
    let connection = Connection::open(&library).expect("the file opens");
    connection
        .execute_batch("PRAGMA foreign_keys = ON")
        .expect("foreign keys are on");
    let forgetting = steps_to_change_a_block(&connection, "changed");
    let nothing_to_forget = steps_to_change_a_block(&connection, "changed again");
    connection
        .execute_batch(
            "DROP TRIGGER note_heights_forgotten_after_block_changed; \
             DROP TRIGGER viewport_anchor_heights_forgotten_after_block_changed;",
        )
        .expect("the triggers that forget saved heights are dropped");
    let no_forgetting_triggers = steps_to_change_a_block(&connection, "changed a third time");
    assert_eq!(
        (
            forgetting - no_forgetting_triggers,
            nothing_to_forget - no_forgetting_triggers
        ),
        (FORGETTING_STEPS, LOOKING_STEPS)
    );
}
