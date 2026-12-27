use std::fmt::Write as _;
use std::path::Path;

use notebook_model::{Id, NoteId, Time};
use notebook_store::{
    FilePart, NotePart, NoteRequest, StorageAnswer, StorageRequest, StoreError, Value,
};
use notebook_sync::SYNC_FILE_PART;

use crate::support::{Asker, ScratchLibrary};

const VERSION_11: &[u8] =
    include_bytes!("../../notebook-store-sqlite/tests/library-files/version-11.sqlite");

const SYNC_PART_HASHES: [(i64, &str); 5] = [
    (1, "a6b6eff114bc4598"),
    (2, "bcfe66d1ecc01cc8"),
    (3, "9c7aa51c605f4ce9"),
    (4, "b212a71d9b0fa870"),
    (5, "072d75057295965d"),
];

fn note_id(number: u32) -> NoteId {
    let [a, b, c, d] = number.to_be_bytes();
    NoteId::new(Id::new(
        Time::from_unix_millis(1_763_500_000_000),
        [2, a, b, c, d, 0, 0, 0, 0, 0],
    ))
}

fn note_texts(asker: &mut Asker, note: u32) -> Vec<String> {
    let request = NoteRequest {
        note: note_id(note),
        part: NotePart::Whole,
    };
    match asker.ask(StorageRequest::ReadNote(request)) {
        Ok(StorageAnswer::Blocks(read)) => read
            .blocks
            .iter()
            .map(|note_block| note_block.block.text().to_owned())
            .collect(),
        other => panic!("the note's blocks are read, not {other:?}"),
    }
}

fn sync_schema(asker: &Asker) -> Vec<Vec<Value>> {
    asker
        .in_part_work(|transaction| {
            Ok(transaction.database().run(
                "SELECT type, name, sql FROM sqlite_schema WHERE name LIKE 'sync\\_%' ESCAPE '\\' \
                 ORDER BY type, name",
                &[],
            )?)
        })
        .expect("the schema is read")
}

fn sync_table_names(asker: &Asker) -> Vec<String> {
    sync_schema(asker)
        .into_iter()
        .filter(|row| row[0] == Value::Text("table".to_owned()))
        .map(|row| match &row[1] {
            Value::Text(name) => name.clone(),
            other => panic!("a name, not {other:?}"),
        })
        .collect()
}

#[test]
fn a_phase_2_file_opened_with_the_sync_part_keeps_its_notes_and_gains_the_engines_three_tables() {
    let library = ScratchLibrary::holding(VERSION_11);
    let mut asker = Asker::start(vec![SYNC_FILE_PART]);
    assert_eq!(asker.open(&library.path()), Ok(StorageAnswer::Opened));
    assert_eq!(
        note_texts(&mut asker, 0),
        ["note 0 block 0", "note 0 block 1", "note 0 block 2"]
    );
    assert_eq!(
        note_texts(&mut asker, 1),
        ["note 1 block 0", "note 1 block 1", "note 1 block 2"]
    );
    assert_eq!(
        sync_table_names(&asker),
        ["sync_held", "sync_library", "sync_records"]
    );
    let library_row = asker
        .in_part_work(|transaction| {
            Ok(transaction.database().run(
                "SELECT only_row, library_id, cursor_seq, cursor_floor FROM sync_library",
                &[],
            )?)
        })
        .expect("read");
    assert_eq!(
        library_row,
        [vec![
            Value::Integer(1),
            Value::Null,
            Value::Integer(0),
            Value::Integer(0)
        ]]
    );
    asker.close();
}

#[test]
fn a_phase_2_file_opened_without_the_sync_part_gains_none_of_its_tables() {
    let library = ScratchLibrary::holding(VERSION_11);
    let mut asker = Asker::start(Vec::new());
    assert_eq!(asker.open(&library.path()), Ok(StorageAnswer::Opened));
    assert_eq!(
        note_texts(&mut asker, 1),
        ["note 1 block 0", "note 1 block 1", "note 1 block 2"]
    );
    assert_eq!(sync_table_names(&asker), Vec::<String>::new());
    asker.close();
}

#[test]
fn a_file_whose_sync_part_has_a_newer_number_is_refused() {
    const NEWER_SYNC_PART: FilePart = FilePart {
        name: "sync",
        steps: &[
            SYNC_FILE_PART.steps[0],
            SYNC_FILE_PART.steps[1],
            SYNC_FILE_PART.steps[2],
            SYNC_FILE_PART.steps[3],
            SYNC_FILE_PART.steps[4],
            "CREATE TABLE sync_later (number INTEGER) STRICT;",
        ],
    };
    let library = ScratchLibrary::new();
    let mut asker = Asker::start(vec![NEWER_SYNC_PART]);
    assert_eq!(asker.open(&library.path()), Ok(StorageAnswer::Opened));
    asker.close();
    let mut asker = Asker::start(vec![SYNC_FILE_PART]);
    assert_eq!(
        asker.open(&library.path()),
        Err(StoreError::NewerFilePart {
            name: "sync".to_owned(),
            part_version: 6,
            known_version: 5,
        })
    );
    asker.close();
}

#[test]
fn a_file_of_the_sync_parts_version_2_keeps_what_was_agreed_and_takes_the_librarys_settings() {
    const VERSION_2_SYNC_PART: FilePart = FilePart {
        name: "sync",
        steps: &[SYNC_FILE_PART.steps[0], SYNC_FILE_PART.steps[1]],
    };
    let agreed_note = [
        Value::Integer(1),
        Value::Bytes(vec![7; 16]),
        Value::Integer(41),
        Value::Bytes(vec![1, 2, 3]),
        Value::Integer(1),
        Value::Bytes(vec![8; 16]),
    ];
    let agreed_settings = [
        Value::Integer(3),
        Value::Bytes(vec![0; 16]),
        Value::Null,
        Value::Bytes(Vec::new()),
        Value::Integer(0),
        Value::Null,
    ];
    let library = ScratchLibrary::new();
    let mut asker = Asker::start(vec![VERSION_2_SYNC_PART]);
    assert_eq!(asker.open(&library.path()), Ok(StorageAnswer::Opened));
    agree(&asker, &agreed_note).expect("version 2 takes a note");
    assert!(agree(&asker, &agreed_settings).is_err());
    asker.close();

    let mut asker = Asker::start(vec![SYNC_FILE_PART]);
    assert_eq!(asker.open(&library.path()), Ok(StorageAnswer::Opened));
    agree(&asker, &agreed_settings).expect("version 3 takes the library's settings");
    assert_eq!(agreed_rows(&asker), [agreed_note, agreed_settings]);
    asker.close();
}

#[test]
fn a_file_of_the_sync_parts_version_3_marks_only_rows_with_a_version_unconfirmed_and_takes_the_ignored_words()
 {
    const VERSION_3_SYNC_PART: FilePart = FilePart {
        name: "sync",
        steps: &[
            SYNC_FILE_PART.steps[0],
            SYNC_FILE_PART.steps[1],
            SYNC_FILE_PART.steps[2],
        ],
    };
    let mut agreed_block = [
        Value::Integer(2),
        Value::Bytes(vec![7; 16]),
        Value::Integer(41),
        Value::Bytes(vec![1, 2, 3]),
        Value::Integer(0),
        Value::Bytes(vec![8; 16]),
    ];
    let agreed_without_version = |kind, unconfirmed| {
        [
            Value::Integer(kind),
            Value::Bytes(vec![9; 16]),
            Value::Null,
            Value::Bytes(vec![4, 5, 6]),
            Value::Integer(unconfirmed),
            Value::Null,
        ]
    };
    let never_pushed_here = agreed_without_version(0, 0);
    let looked_for_by_a_pull = agreed_without_version(1, 1);
    let agreed_words = [
        Value::Integer(4),
        Value::Bytes(vec![0; 16]),
        Value::Null,
        Value::Bytes(Vec::new()),
        Value::Integer(0),
        Value::Null,
    ];
    let library = ScratchLibrary::new();
    let mut asker = Asker::start(vec![VERSION_3_SYNC_PART]);
    assert_eq!(asker.open(&library.path()), Ok(StorageAnswer::Opened));
    for row in [&never_pushed_here, &looked_for_by_a_pull, &agreed_block] {
        agree(&asker, row).expect("version 3 takes the row");
    }
    assert!(agree(&asker, &agreed_words).is_err());
    asker.close();

    let mut asker = Asker::start(vec![SYNC_FILE_PART]);
    assert_eq!(asker.open(&library.path()), Ok(StorageAnswer::Opened));
    agree(&asker, &agreed_words).expect("version 4 takes the ignored words");
    agreed_block[4] = Value::Integer(1);
    assert_eq!(
        agreed_rows(&asker),
        [
            never_pushed_here,
            looked_for_by_a_pull,
            agreed_block,
            agreed_words
        ]
    );
    asker.close();
}

/// Leaves the closed file as a build from before the ignored words would have it after passing over their record.
pub fn leave_as_the_build_before_ignored_words(library_file: &Path) {
    let mut asker = Asker::start(vec![SYNC_FILE_PART]);
    assert_eq!(asker.open(library_file), Ok(StorageAnswer::Opened));
    asker
        .in_part_work(|transaction| {
            for statement in [
                "DELETE FROM ignored_words",
                "DELETE FROM sync_records WHERE record_kind = 4",
                "UPDATE file_parts SET version = 3 WHERE name = 'sync'",
            ] {
                transaction.database().run(statement, &[])?;
            }
            Ok(())
        })
        .expect("the file is changed");
    asker.close();
}

/// Leaves the closed file as a build of the sync part's version 4 would have it.
pub fn leave_as_version_4_of_the_sync_part(library_file: &Path) {
    let mut asker = Asker::start(vec![SYNC_FILE_PART]);
    assert_eq!(asker.open(library_file), Ok(StorageAnswer::Opened));
    asker
        .in_part_work(|transaction| {
            for statement in [
                "ALTER TABLE sync_records DROP COLUMN never_held",
                "UPDATE file_parts SET version = 4 WHERE name = 'sync'",
            ] {
                transaction.database().run(statement, &[])?;
            }
            Ok(())
        })
        .expect("the file is changed");
    asker.close();
}

fn agreed_rows(asker: &Asker) -> Vec<Vec<Value>> {
    asker
        .in_part_work(|transaction| {
            Ok(transaction.database().run(
                "SELECT record_kind, id, version, base, unconfirmed, parent_id FROM sync_records \
                 ORDER BY record_kind",
                &[],
            )?)
        })
        .expect("read")
}

fn agree(asker: &Asker, row: &[Value; 6]) -> Result<(), StoreError> {
    let [kind, id, version, base, unconfirmed, parent] = row.clone();
    asker.in_part_work(move |transaction| {
        transaction.database().run(
            "INSERT INTO sync_records (record_kind, id, version, base, unconfirmed, parent_id) \
             VALUES (:kind, :id, :version, :base, :unconfirmed, :parent)",
            &[
                (":kind", kind),
                (":id", id),
                (":version", version),
                (":base", base),
                (":unconfirmed", unconfirmed),
                (":parent", parent),
            ],
        )?;
        Ok(())
    })
}

fn fnv1a_64(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[test]
fn the_sync_parts_tables_cannot_change_while_its_number_stays_the_same() {
    let library = ScratchLibrary::new();
    let mut asker = Asker::start(vec![SYNC_FILE_PART]);
    assert_eq!(asker.open(&library.path()), Ok(StorageAnswer::Opened));
    let mut text = String::new();
    for row in sync_schema(&asker) {
        let cells: Vec<String> = row
            .iter()
            .map(|value| match value {
                Value::Text(text) => text.clone(),
                other => format!("{other:?}"),
            })
            .collect();
        writeln!(text, "{}", cells.join("\u{1f}")).expect("written");
    }
    asker.close();
    let hash = format!("{:016x}", fnv1a_64(&text));
    let last = SYNC_PART_HASHES.last().expect("at least one version");
    assert!(
        *last == (SYNC_FILE_PART.version(), hash.as_str()),
        "The sync part's tables are:\n{text}\nTheir hash is {hash}. If they changed, add a step to SYNC_FILE_PART \
         and add ({}, \"{hash}\") to SYNC_PART_HASHES. Never edit a line that is already there.",
        SYNC_FILE_PART.version() + 1
    );
}
