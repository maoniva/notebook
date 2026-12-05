use notebook_model::BlockId;
use notebook_store::{NotePart, NoteRequest, Save, StorageAnswer, StorageRequest, StoreError};

use rusqlite::Connection;

use crate::support::{Asker, block_id, new_library, note_id, notebook_save};

fn save(asker: &mut Asker, save: Save) {
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

fn read_note(asker: &mut Asker, note: u32, part: NotePart) -> Vec<BlockId> {
    let request = NoteRequest {
        note: note_id(note),
        part,
    };
    match asker.ask(StorageRequest::ReadNote(request)) {
        Ok(StorageAnswer::Blocks(read)) => {
            let blocks = read.blocks;
            assert!(
                blocks
                    .iter()
                    .all(|note_block| note_block.note == note_id(note))
            );
            blocks
                .iter()
                .map(|note_block| note_block.block.id())
                .collect()
        }
        other => panic!("the note's blocks are read, not {other:?}"),
    }
}

#[test]
fn the_first_blocks_of_a_note_are_read_without_crossing_into_the_next() {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(3, 5));
    assert_eq!(
        read_note(&mut asker, 1, NotePart::First(2)),
        [5, 6].map(block_id)
    );
    assert_eq!(
        read_note(&mut asker, 1, NotePart::First(100)),
        [5, 6, 7, 8, 9].map(block_id)
    );
}

#[test]
fn the_last_blocks_of_a_note_come_back_in_notebook_order() {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(3, 5));
    assert_eq!(
        read_note(&mut asker, 2, NotePart::Last(3)),
        [12, 13, 14].map(block_id)
    );
    assert_eq!(
        read_note(&mut asker, 0, NotePart::Last(100)),
        [0, 1, 2, 3, 4].map(block_id)
    );
}

#[test]
fn a_whole_note_is_read_in_notebook_order() {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(3, 5));
    assert_eq!(
        read_note(&mut asker, 1, NotePart::Whole),
        [5, 6, 7, 8, 9].map(block_id)
    );
}

#[test]
fn reading_a_note_that_is_not_there_is_refused() {
    let mut asker = Asker::open_new();
    let request = NoteRequest {
        note: note_id(4),
        part: NotePart::First(1),
    };
    assert_eq!(
        asker.ask(StorageRequest::ReadNote(request)),
        Err(StoreError::UnknownNote)
    );
}

#[test]
fn a_line_break_an_older_build_kept_in_a_stored_block_reads_as_a_space() {
    let library = new_library();
    let mut asker = Asker::open(&library);
    save(&mut asker, notebook_save(1, 2));
    asker.close();
    let connection = Connection::open(&library).expect("the file opens");
    connection
        .execute(
            "UPDATE blocks SET text = ?1 WHERE block_row = (SELECT min(block_row) FROM blocks)",
            ["one\u{2028}two\u{b}three"],
        )
        .expect("the block changes");
    drop(connection);
    let mut asker = Asker::open(&library);
    let request = NoteRequest {
        note: note_id(0),
        part: NotePart::Whole,
    };
    let texts: Vec<String> = match asker.ask(StorageRequest::ReadNote(request)) {
        Ok(StorageAnswer::Blocks(read)) => read
            .blocks
            .iter()
            .map(|note_block| note_block.block.text().to_owned())
            .collect(),
        other => panic!("the note's blocks are read, not {other:?}"),
    };
    assert_eq!(texts, ["one two three", "note 0 block 1"]);
}
