use notebook_model::{NotebookId, SettingsHolder, Time};
use notebook_store::{
    ChangeNumber, Content, ContentId, NoteToPut, NotebookToPut, Save, StorageAnswer,
    StorageRequest, Value,
};
use notebook_sync::{
    Agreed, JoinedLibrary, PartWorkAnswer, PushedRecord, SYNC_FILE_PART, StoredSession,
    SyncLibraryRow, SyncPartWork, payload,
};
use sync_protocol::{
    Cursor, DeviceId, Generation, LibraryId, Sequence, SessionToken, Timestamp, Version,
};

use crate::notes::{CREATED, block_id, library_of_notes, note_block, note_id, notebook_id};
use crate::support::{Asker, ScratchLibrary, font_of};

#[derive(Debug, PartialEq, Eq)]
struct RecordRow {
    kind: i64,
    id: Vec<u8>,
    version: Option<i64>,
    base: Vec<u8>,
    parent: Option<Vec<u8>>,
    unconfirmed: i64,
}

fn opened_holding(save: Save) -> (Asker, ScratchLibrary) {
    let library = ScratchLibrary::new();
    let mut asker = Asker::start(vec![SYNC_FILE_PART]);
    assert_eq!(asker.open(&library.path()), Ok(StorageAnswer::Opened));
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
    (asker, library)
}

fn opened_with_a_note_of_two_blocks() -> (Asker, ScratchLibrary) {
    opened_holding(library_of_notes(&[2]))
}

fn run(asker: &Asker, work: SyncPartWork) -> PartWorkAnswer {
    asker
        .in_part_work(move |transaction| work.run(transaction))
        .expect("the part work runs")
}

fn bytes_of_id(id: ContentId) -> Vec<u8> {
    id.id().to_bytes().to_vec()
}

fn record_rows(asker: &Asker) -> Vec<RecordRow> {
    let rows = asker
        .in_part_work(|transaction| {
            Ok(transaction.database().run(
                "SELECT record_kind, id, version, base, parent_id, unconfirmed FROM sync_records \
                 ORDER BY record_kind, id",
                &[],
            )?)
        })
        .expect("the rows are read");
    let integer = |value: &Value| match value {
        Value::Integer(number) => Some(*number),
        _ => None,
    };
    let bytes = |value: &Value| match value {
        Value::Bytes(bytes) => Some(bytes.clone()),
        _ => None,
    };
    rows.iter()
        .map(|row| RecordRow {
            kind: integer(&row[0]).expect("a kind"),
            id: bytes(&row[1]).expect("an id"),
            version: integer(&row[2]),
            base: bytes(&row[3]).expect("a base"),
            parent: bytes(&row[4]),
            unconfirmed: integer(&row[5]).expect("a flag"),
        })
        .collect()
}

fn queue(asker: &Asker) -> Vec<(ContentId, ChangeNumber, bool, bool)> {
    match run(
        asker,
        SyncPartWork::ReadChangeQueue {
            after: ChangeNumber(0),
            count: 64,
        },
    ) {
        PartWorkAnswer::ChangeQueue(rows) => rows
            .into_iter()
            .map(|row| {
                (
                    row.change.id,
                    row.change.change_number,
                    row.change.content.is_some(),
                    row.held_back,
                )
            })
            .collect(),
        other => panic!("the change queue is not read: {other:?}"),
    }
}

fn block_0() -> ContentId {
    ContentId::Block(block_id(0, 0))
}

fn block_1() -> ContentId {
    ContentId::Block(block_id(0, 1))
}

fn note_0() -> ContentId {
    ContentId::Note(note_id(0))
}

fn the_notebook() -> ContentId {
    ContentId::Notebook(notebook_id())
}

fn block_0_payload() -> Vec<u8> {
    payload(&Content::Block(note_block(0, 0, "Block 0 of note 0")))
}

const fn saved(id: ContentId, change_number: i64, version: u64, base: Vec<u8>) -> PushedRecord {
    PushedRecord::Saved {
        id,
        change_number: ChangeNumber(change_number),
        agreed: Agreed {
            version: Version::new(version),
            base,
        },
    }
}

fn row(id: ContentId, version: Option<i64>, base: &[u8], parent: Option<ContentId>) -> RecordRow {
    RecordRow {
        kind: match id {
            ContentId::Notebook(_) => 0,
            ContentId::Note(_) => 1,
            ContentId::Block(_) => 2,
            ContentId::LibrarySettings => 3,
            ContentId::IgnoredWords => 4,
        },
        id: bytes_of_id(id),
        version,
        base: base.to_vec(),
        parent: parent.map(bytes_of_id),
        unconfirmed: 0,
    }
}

const fn library_7() -> LibraryId {
    LibraryId::new([7; 16])
}

const fn session_of(byte: u8, expires: u64) -> StoredSession {
    StoredSession {
        token: SessionToken::new([byte; 32]),
        expires: Timestamp::new(expires).expect("a timestamp"),
    }
}

const fn joined_by_device_9(left_library: Option<LibraryId>) -> JoinedLibrary {
    JoinedLibrary {
        library: library_7(),
        device: DeviceId::new([9; 32]),
        generation: Generation::new(3).expect("a generation"),
        session: session_of(4, 1_800_604_800_000),
        left_library,
    }
}

#[test]
fn a_cursor_written_is_the_cursor_read_and_a_new_file_holds_none() {
    let (mut asker, _library) = opened_with_a_note_of_two_blocks();
    let before = run(&asker, SyncPartWork::ReadCursor);
    let cursor = Cursor {
        generation: Generation::new(2).expect("a generation"),
        seq: Sequence::new(41).expect("a sequence"),
        floor: Sequence::new(5).expect("a sequence"),
    };

    run(&asker, SyncPartWork::WriteCursor(cursor));

    assert_eq!(before, PartWorkAnswer::Cursor(None));
    assert_eq!(
        run(&asker, SyncPartWork::ReadCursor),
        PartWorkAnswer::Cursor(Some(cursor))
    );
    assert_eq!(asker.ask(StorageRequest::Close), Ok(StorageAnswer::Closed));
}

#[test]
fn a_saved_push_stores_its_version_base_and_parent_over_what_was_there_and_settles_its_queue_row() {
    let (asker, _library) = opened_with_a_note_of_two_blocks();
    run(
        &asker,
        SyncPartWork::RecordsPushed(vec![PushedRecord::VersionMoved {
            id: block_0(),
            version: Version::new(2),
        }]),
    );
    let queued_before = queue(&asker);

    run(
        &asker,
        SyncPartWork::RecordsPushed(vec![saved(block_0(), 3, 5, block_0_payload())]),
    );

    assert_eq!(
        queued_before,
        [
            (the_notebook(), ChangeNumber(1), true, false),
            (note_0(), ChangeNumber(2), true, false),
            (block_0(), ChangeNumber(3), true, false),
            (block_1(), ChangeNumber(4), true, false),
        ]
    );
    assert_eq!(
        queue(&asker),
        [
            (the_notebook(), ChangeNumber(1), true, false),
            (note_0(), ChangeNumber(2), true, false),
            (block_1(), ChangeNumber(4), true, false),
        ]
    );
    assert_eq!(
        record_rows(&asker),
        [row(block_0(), Some(5), &block_0_payload(), Some(note_0()))]
    );
}

#[test]
fn a_settled_push_forgets_what_was_agreed_only_when_told_and_settles_its_queue_row() {
    let (asker, _library) = opened_with_a_note_of_two_blocks();
    run(
        &asker,
        SyncPartWork::RecordsPushed(vec![
            saved(block_0(), 3, 5, b"block 0".to_vec()),
            saved(block_1(), 1, 6, b"block 1".to_vec()),
        ]),
    );

    run(
        &asker,
        SyncPartWork::RecordsPushed(vec![
            PushedRecord::Settled {
                id: block_0(),
                change_number: ChangeNumber(3),
                forget: true,
            },
            PushedRecord::Settled {
                id: block_1(),
                change_number: ChangeNumber(4),
                forget: false,
            },
        ]),
    );

    assert_eq!(
        queue(&asker),
        [
            (the_notebook(), ChangeNumber(1), true, false),
            (note_0(), ChangeNumber(2), true, false),
        ]
    );
    assert_eq!(
        record_rows(&asker),
        [row(block_1(), Some(6), b"block 1", None)]
    );
}

#[test]
fn a_moved_version_keeps_the_base_and_a_tombstone_empties_it_and_neither_settles_the_queue() {
    let (asker, _library) = opened_with_a_note_of_two_blocks();
    run(
        &asker,
        SyncPartWork::RecordsPushed(vec![
            saved(block_0(), 1, 5, b"block 0".to_vec()),
            saved(block_1(), 1, 6, b"block 1".to_vec()),
        ]),
    );

    run(
        &asker,
        SyncPartWork::RecordsPushed(vec![
            PushedRecord::VersionMoved {
                id: block_0(),
                version: Version::new(8),
            },
            PushedRecord::VersionMoved {
                id: note_0(),
                version: None,
            },
            PushedRecord::Tombstoned {
                id: block_1(),
                version: Version::new(9).expect("a version"),
            },
        ]),
    );

    assert_eq!(queue(&asker).len(), 4);
    assert_eq!(
        record_rows(&asker),
        [
            row(note_0(), None, b"", None),
            row(block_0(), Some(8), b"block 0", None),
            row(block_1(), Some(9), b"", None),
        ]
    );
}

#[test]
fn a_blocks_deletion_is_held_back_while_its_notes_record_is_gone_here_and_still_agreed() {
    let (mut asker, _library) = opened_with_a_note_of_two_blocks();
    let note_payload = payload(
        &asker
            .in_part_work(|transaction| transaction.read_content(ContentId::Note(note_id(0))))
            .expect("the note is read")
            .content
            .expect("the note is stored"),
    );
    run(
        &asker,
        SyncPartWork::RecordsPushed(vec![
            saved(note_0(), 2, 5, note_payload),
            saved(block_0(), 3, 6, block_0_payload()),
        ]),
    );
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(Save {
            notes_to_remove: vec![note_id(0)],
            blocks_to_remove: vec![block_id(0, 0), block_id(0, 1)],
            ..Save::default()
        }))),
        Ok(StorageAnswer::Saved)
    );

    assert_eq!(
        queue(&asker),
        [
            (the_notebook(), ChangeNumber(1), true, false),
            (block_0(), ChangeNumber(5), false, true),
            (block_1(), ChangeNumber(6), false, false),
            (note_0(), ChangeNumber(7), false, false),
        ]
    );
}

#[test]
fn a_new_file_holds_an_empty_sync_library_row() {
    let (asker, _library) = opened_with_a_note_of_two_blocks();

    assert_eq!(
        run(&asker, SyncPartWork::ReadSyncLibrary),
        PartWorkAnswer::SyncLibrary(SyncLibraryRow::default())
    );
}

#[test]
fn joining_points_the_file_at_the_library_forgets_every_version_keeps_every_base_and_queues_everything()
 {
    let (asker, _library) = opened_with_a_note_of_two_blocks();
    run(
        &asker,
        SyncPartWork::RecordsPushed(vec![
            saved(the_notebook(), 1, 4, b"notebook".to_vec()),
            saved(note_0(), 2, 5, b"note".to_vec()),
            saved(block_0(), 3, 6, b"block 0".to_vec()),
            saved(block_1(), 4, 7, b"block 1".to_vec()),
        ]),
    );
    run(
        &asker,
        SyncPartWork::StartPullFromStart {
            generation: Generation::new(2).expect("a generation"),
            forget_versions: false,
        },
    );

    let answer = run(
        &asker,
        SyncPartWork::JoinLibrary(joined_by_device_9(Some(LibraryId::new([8; 16])))),
    );

    assert_eq!(answer, PartWorkAnswer::Joined { starter: None });
    assert_eq!(
        run(&asker, SyncPartWork::ReadSyncLibrary),
        PartWorkAnswer::SyncLibrary(SyncLibraryRow {
            library: Some(library_7()),
            device: Some(DeviceId::new([9; 32])),
            session: Some(session_of(4, 1_800_604_800_000)),
            left_library: Some(LibraryId::new([8; 16])),
        })
    );
    assert_eq!(
        run(&asker, SyncPartWork::ReadCursor),
        PartWorkAnswer::Cursor(Some(Cursor {
            generation: Generation::new(3).expect("a generation"),
            seq: Sequence::SMALLEST,
            floor: Sequence::SMALLEST,
        }))
    );
    assert_eq!(
        record_rows(&asker),
        [
            row(the_notebook(), None, b"notebook", None),
            row(note_0(), None, b"note", None),
            row(block_0(), None, b"block 0", None),
            row(block_1(), None, b"block 1", None),
        ]
    );
    assert_eq!(
        queue(&asker),
        [
            (the_notebook(), ChangeNumber(5), true, false),
            (note_0(), ChangeNumber(6), true, false),
            (block_0(), ChangeNumber(7), true, false),
            (block_1(), ChangeNumber(8), true, false),
        ]
    );
}

#[test]
fn a_session_written_is_kept_and_a_library_left_is_forgotten() {
    let (asker, _library) = opened_with_a_note_of_two_blocks();
    run(
        &asker,
        SyncPartWork::JoinLibrary(joined_by_device_9(Some(LibraryId::new([8; 16])))),
    );

    run(
        &asker,
        SyncPartWork::WriteSession(session_of(6, 1_801_000_000_000)),
    );
    run(&asker, SyncPartWork::ForgetLeftLibrary);

    assert_eq!(
        run(&asker, SyncPartWork::ReadSyncLibrary),
        PartWorkAnswer::SyncLibrary(SyncLibraryRow {
            library: Some(library_7()),
            device: Some(DeviceId::new([9; 32])),
            session: Some(session_of(6, 1_801_000_000_000)),
            left_library: None,
        })
    );
}

fn starter() -> NotebookId {
    NotebookId::new(crate::notes::id([1, 9, 0, 0, 0, 0, 0, 0, 0, 0]))
}

fn starter_library() -> Save {
    let mut save = crate::notes::note_of_blocks(0, [String::new()]);
    save.notebooks = vec![NotebookToPut {
        id: starter(),
        name: "Notebook".to_owned(),
        created: Time::from_unix_millis(CREATED),
    }];
    save.notes = vec![NoteToPut {
        notebook: starter(),
        ..save.notes[0]
    }];
    save
}

#[test]
fn an_untouched_starter_notebook_is_found_at_joining_and_dropped_blocks_first() {
    let (asker, _library) = opened_holding(starter_library());

    let joined = run(&asker, SyncPartWork::JoinLibrary(joined_by_device_9(None)));
    let to_drop = run(&asker, SyncPartWork::ReadStarterToDrop(starter()));

    assert_eq!(
        joined,
        PartWorkAnswer::Joined {
            starter: Some(starter())
        }
    );
    assert_eq!(
        to_drop,
        PartWorkAnswer::StarterToDrop(vec![
            (ContentId::Block(block_id(0, 0)), Some(ChangeNumber(6))),
            (ContentId::Note(note_id(0)), Some(ChangeNumber(5))),
            (ContentId::Notebook(starter()), Some(ChangeNumber(4))),
        ])
    );
}

#[test]
fn a_starter_notebook_given_a_synced_setting_is_not_untouched_and_is_kept() {
    let mut save = starter_library();
    save.settings.synced = vec![font_of(SettingsHolder::Notebook(starter()), "system", 1)];
    let (asker, _library) = opened_holding(save);

    let joined = run(&asker, SyncPartWork::JoinLibrary(joined_by_device_9(None)));
    let to_drop = run(&asker, SyncPartWork::ReadStarterToDrop(starter()));

    assert_eq!(joined, PartWorkAnswer::Joined { starter: None });
    assert_eq!(to_drop, PartWorkAnswer::StarterToDrop(Vec::new()));
}

fn agree_every_record(asker: &Asker) {
    run(
        asker,
        SyncPartWork::RecordsPushed(vec![
            saved(the_notebook(), 1, 4, b"notebook".to_vec()),
            saved(note_0(), 2, 5, b"note".to_vec()),
            saved(block_0(), 3, 6, b"block 0".to_vec()),
            saved(block_1(), 4, 7, b"block 1".to_vec()),
        ]),
    );
}

#[test]
fn a_pull_from_the_start_of_a_new_generation_marks_every_record_unconfirmed_and_forgets_every_version()
 {
    let (asker, _library) = opened_with_a_note_of_two_blocks();
    agree_every_record(&asker);

    run(
        &asker,
        SyncPartWork::StartPullFromStart {
            generation: Generation::new(4).expect("a generation"),
            forget_versions: true,
        },
    );

    let unconfirmed = |id, base: &[u8]| RecordRow {
        unconfirmed: 1,
        ..row(id, None, base, None)
    };
    assert_eq!(
        record_rows(&asker),
        [
            unconfirmed(the_notebook(), b"notebook"),
            unconfirmed(note_0(), b"note"),
            unconfirmed(block_0(), b"block 0"),
            unconfirmed(block_1(), b"block 1"),
        ]
    );
    assert_eq!(
        run(&asker, SyncPartWork::ReadCursor),
        PartWorkAnswer::Cursor(Some(Cursor {
            generation: Generation::new(4).expect("a generation"),
            seq: Sequence::SMALLEST,
            floor: Sequence::SMALLEST,
        }))
    );
}

#[test]
fn a_pull_from_the_start_after_an_expired_cursor_keeps_every_version_and_confirms_what_it_sees() {
    let (asker, _library) = opened_with_a_note_of_two_blocks();
    agree_every_record(&asker);
    run(
        &asker,
        SyncPartWork::StartPullFromStart {
            generation: Generation::SMALLEST,
            forget_versions: false,
        },
    );

    run(
        &asker,
        SyncPartWork::ConfirmRecords(vec![block_1(), note_0()]),
    );

    let unconfirmed = |row: RecordRow| RecordRow {
        unconfirmed: 1,
        ..row
    };
    assert_eq!(
        record_rows(&asker),
        [
            unconfirmed(row(the_notebook(), Some(4), b"notebook", None)),
            row(note_0(), Some(5), b"note", None),
            unconfirmed(row(block_0(), Some(6), b"block 0", None)),
            row(block_1(), Some(7), b"block 1", None),
        ]
    );
}

#[test]
fn the_records_still_unconfirmed_are_read_notes_blocks_settings_ignored_words_then_notebooks() {
    let (asker, _library) = opened_with_a_note_of_two_blocks();
    agree_every_record(&asker);
    run(
        &asker,
        SyncPartWork::RecordsPushed(vec![
            saved(ContentId::LibrarySettings, 5, 8, b"settings".to_vec()),
            saved(ContentId::IgnoredWords, 6, 9, b"words".to_vec()),
        ]),
    );
    run(
        &asker,
        SyncPartWork::StartPullFromStart {
            generation: Generation::SMALLEST,
            forget_versions: false,
        },
    );

    let first = run(
        &asker,
        SyncPartWork::ReadUnconfirmed {
            after: None,
            count: 2,
        },
    );
    let rest = run(
        &asker,
        SyncPartWork::ReadUnconfirmed {
            after: Some(block_0()),
            count: 2,
        },
    );
    let last = run(
        &asker,
        SyncPartWork::ReadUnconfirmed {
            after: Some(ContentId::LibrarySettings),
            count: 2,
        },
    );

    assert_eq!(
        first,
        PartWorkAnswer::Unconfirmed {
            gone: vec![note_0(), block_0()],
            last_read: Some(block_0()),
        }
    );
    assert_eq!(
        rest,
        PartWorkAnswer::Unconfirmed {
            gone: vec![block_1(), ContentId::LibrarySettings],
            last_read: Some(ContentId::LibrarySettings),
        }
    );
    assert_eq!(
        last,
        PartWorkAnswer::Unconfirmed {
            gone: vec![ContentId::IgnoredWords, the_notebook()],
            last_read: Some(the_notebook()),
        }
    );
}

#[test]
fn a_note_never_pushed_and_queued_beside_a_tombstone_is_not_gone_when_a_pull_starts_over() {
    let (asker, _library) = opened_with_a_note_of_two_blocks();
    run(
        &asker,
        SyncPartWork::RecordsPushed(vec![saved(block_0(), 3, 6, block_0_payload())]),
    );
    run(
        &asker,
        SyncPartWork::QueueBesideTombstone {
            record: block_0(),
            version: Version::new(9).expect("a version"),
            after: None,
        },
    );
    run(
        &asker,
        SyncPartWork::StartPullFromStart {
            generation: Generation::SMALLEST,
            forget_versions: false,
        },
    );

    let answer = run(
        &asker,
        SyncPartWork::ReadUnconfirmed {
            after: None,
            count: 64,
        },
    );

    assert_eq!(
        answer,
        PartWorkAnswer::Unconfirmed {
            gone: vec![block_0()],
            last_read: Some(block_0()),
        }
    );
}

#[test]
fn a_block_answered_tombstone_queues_its_note_beside_it_and_stores_the_tombstones_version() {
    let (asker, _library) = opened_with_a_note_of_two_blocks();
    agree_every_record(&asker);

    let answer = run(
        &asker,
        SyncPartWork::QueueBesideTombstone {
            record: block_0(),
            version: Version::new(9).expect("a version"),
            after: None,
        },
    );

    assert_eq!(
        answer,
        PartWorkAnswer::QueuedBeside {
            queued: vec![note_0()],
            last: None,
        }
    );
    assert_eq!(queue(&asker), [(note_0(), ChangeNumber(5), true, false)]);
    assert_eq!(
        record_rows(&asker),
        [
            row(the_notebook(), Some(4), b"notebook", None),
            row(note_0(), None, b"note", None),
            row(block_0(), Some(9), b"", None),
            row(block_1(), Some(7), b"block 1", None),
        ]
    );
}
