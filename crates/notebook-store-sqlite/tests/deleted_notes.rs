use notebook_model::{NoteId, NoteOrder, Time};
use notebook_store::{
    BlocksRequest, DeletedNote, Direction, LaunchPlace, LaunchRequest, LaunchedNotebook, NotePart,
    NoteRequest, NoteSummary, PlaceRequest, Save, StorageAnswer, StorageRequest, StoreError,
};

use crate::support::{
    Asker, CREATED, ENVIRONMENT, block_id, note_id, note_to_put, notebook_id, notebook_save,
};

fn saved(asker: &mut Asker, save: Save) {
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

fn deleted_at(note: u32, millis: i64) -> Save {
    let mut put = note_to_put(note);
    put.deleted = Some(Time::from_unix_millis(CREATED + millis));
    Save {
        notes: vec![put],
        ..Save::default()
    }
}

fn launch(asker: &mut Asker) -> LaunchedNotebook {
    let request = LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        notebook: None,
        note_order: None,
        environment: ENVIRONMENT,
        blocks_before: 10,
        blocks_after: 10,
        now: Time::from_unix_millis(CREATED + 9000),
    };
    match asker.ask(StorageRequest::ReadAtLaunch(request)) {
        Ok(StorageAnswer::ReadAtLaunch(Some(notebook))) => *notebook,
        other => panic!("the launch read finds a notebook, not {other:?}"),
    }
}

fn note_numbers(notes: impl IntoIterator<Item = NoteId>) -> Vec<u32> {
    notes
        .into_iter()
        .map(|note| {
            (0..4)
                .find(|number| note_id(*number) == note)
                .expect("a note")
        })
        .collect()
}

fn deleted_notes(asker: &mut Asker) -> Vec<DeletedNote> {
    match asker.ask(StorageRequest::ReadDeletedNotes(notebook_id())) {
        Ok(StorageAnswer::DeletedNotes(deleted)) => deleted,
        other => panic!("the deleted notes are read, not {other:?}"),
    }
}

fn asker_with_two_of_four_notes_deleted() -> Asker {
    let mut asker = Asker::open_new();
    saved(&mut asker, notebook_save(4, 2));
    saved(&mut asker, deleted_at(2, 7000));
    saved(&mut asker, deleted_at(0, 8000));
    asker
}

#[test]
fn a_deleted_note_is_in_no_read_of_its_notebook() {
    let mut asker = asker_with_two_of_four_notes_deleted();
    let notebook = launch(&mut asker);
    assert_eq!(
        note_numbers(notebook.notes.iter().map(|note| note.id)),
        [1, 3]
    );
    let block_texts: Vec<&str> = notebook
        .blocks
        .iter()
        .map(|note_block| note_block.block.text())
        .collect();
    assert_eq!(
        block_texts,
        [
            "note 1 block 0",
            "note 1 block 1",
            "note 3 block 0",
            "note 3 block 1"
        ]
    );
    assert_eq!(notebook.notebooks[0].note_count, 2);
}

#[test]
fn reading_from_a_block_of_a_deleted_note_is_answered_as_an_unknown_block() {
    let mut asker = asker_with_two_of_four_notes_deleted();
    let request = BlocksRequest {
        from: block_id(4),
        direction: Direction::Forward,
        count: 5,
        note_order: NoteOrder::Modified,
    };
    assert_eq!(
        asker.ask(StorageRequest::ReadBlocks(request)),
        Err(StoreError::UnknownBlock)
    );
}

#[test]
fn reading_around_a_place_in_a_deleted_note_is_answered_as_an_unknown_note() {
    let mut asker = asker_with_two_of_four_notes_deleted();
    let request = PlaceRequest {
        note: note_id(2),
        order: 0,
        blocks_before: 2,
        blocks_after: 2,
        note_order: NoteOrder::Modified,
    };
    assert_eq!(
        asker.ask(StorageRequest::ReadAround(request)),
        Err(StoreError::UnknownNote)
    );
}

#[test]
fn the_deleted_notes_are_read_by_when_they_were_deleted_with_their_summaries() {
    let mut asker = asker_with_two_of_four_notes_deleted();
    let deleted = deleted_notes(&mut asker);
    assert_eq!(
        deleted,
        [
            DeletedNote {
                summary: NoteSummary {
                    id: note_id(2),
                    created: Time::from_unix_millis(CREATED + 2),
                    modified: Time::from_unix_millis(CREATED + 1002),
                    written: None,
                    block_count: 2,
                    text_bytes: 28,
                    large_heading_count: 0,
                    small_heading_count: 0,
                    height: None,
                    preview: Some("note 2 block 0".to_owned()),
                },
                deleted: Time::from_unix_millis(CREATED + 7000),
            },
            DeletedNote {
                summary: NoteSummary {
                    id: note_id(0),
                    created: Time::from_unix_millis(CREATED),
                    modified: Time::from_unix_millis(CREATED + 1000),
                    written: None,
                    block_count: 2,
                    text_bytes: 28,
                    large_heading_count: 0,
                    small_heading_count: 0,
                    height: None,
                    preview: Some("note 0 block 0".to_owned()),
                },
                deleted: Time::from_unix_millis(CREATED + 8000),
            },
        ]
    );
}

#[test]
fn a_restored_note_comes_back_with_its_blocks_and_leaves_the_deleted_notes() {
    let mut asker = asker_with_two_of_four_notes_deleted();
    saved(
        &mut asker,
        Save {
            notes: vec![note_to_put(2)],
            ..Save::default()
        },
    );
    let notebook = launch(&mut asker);
    assert_eq!(
        note_numbers(notebook.notes.iter().map(|note| note.id)),
        [1, 2, 3]
    );
    assert_eq!(
        note_numbers(
            deleted_notes(&mut asker)
                .iter()
                .map(|deleted| deleted.summary.id)
        ),
        [0]
    );
    let request = NoteRequest {
        note: note_id(2),
        part: NotePart::Whole,
    };
    let Ok(StorageAnswer::Blocks(read)) = asker.ask(StorageRequest::ReadNote(request)) else {
        panic!("the restored note is read");
    };
    let texts: Vec<&str> = read
        .blocks
        .iter()
        .map(|note_block| note_block.block.text())
        .collect();
    assert_eq!(texts, ["note 2 block 0", "note 2 block 1"]);
}

#[test]
fn a_note_deleted_for_good_leaves_the_deleted_notes_with_its_blocks() {
    let mut asker = asker_with_two_of_four_notes_deleted();
    saved(
        &mut asker,
        Save {
            notes_to_remove: vec![note_id(2), note_id(0)],
            ..Save::default()
        },
    );
    assert_eq!(deleted_notes(&mut asker), []);
    let request = NoteRequest {
        note: note_id(2),
        part: NotePart::Whole,
    };
    assert_eq!(
        asker.ask(StorageRequest::ReadNote(request)),
        Err(StoreError::UnknownNote)
    );
}
