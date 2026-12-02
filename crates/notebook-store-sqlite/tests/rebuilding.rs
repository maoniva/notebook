use notebook_model::{Block, Kind};
use notebook_store::{NoteBlock, Save, StorageRequest};
use rusqlite::Connection;

use crate::support::{Asker, block_id, new_library, note_blocks, notebook_save};

fn counts(connection: &Connection) -> Vec<(i64, i64, i64, i64)> {
    let mut statement = connection
        .prepare(
            "SELECT block_count, text_bytes, large_heading_count, small_heading_count \
             FROM notes ORDER BY note_row",
        )
        .expect("prepared");
    statement
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .expect("read")
        .collect::<Result<_, _>>()
        .expect("rows")
}

fn of_kind(note_block: NoteBlock, kind: Kind) -> NoteBlock {
    let mut parts = note_block.block.into_parts();
    parts.kind = kind;
    NoteBlock {
        note: note_block.note,
        block: Block::new(parts).expect("a block"),
    }
}

fn with_headings(mut save: Save) -> Save {
    let kinds = [Kind::LargeHeading, Kind::SmallHeading, Kind::SmallHeading];
    save.blocks = save
        .blocks
        .into_iter()
        .zip(kinds.into_iter().cycle())
        .map(|(note_block, kind)| of_kind(note_block, kind))
        .collect();
    save
}

#[test]
fn the_values_kept_by_triggers_are_what_rebuilding_from_blocks_gives() {
    let path = new_library();
    let mut asker = Asker::open(&path);
    let mut changes = notebook_save(0, 0);
    changes.blocks = note_blocks(1, &["é", "a longer text than before"], 4);
    changes.blocks_to_remove = vec![block_id(7)];
    for save in [with_headings(notebook_save(3, 4)), changes, Save::default()] {
        asker
            .ask(StorageRequest::Save(Box::new(save)))
            .expect("saved");
    }
    asker.close();

    let connection = Connection::open(&path).expect("the file opens");
    let kept = counts(&connection);
    assert_eq!(kept, [(4, 56, 2, 2), (3, 41, 1, 0), (4, 56, 1, 3)]);
    connection
        .execute_batch(
            "UPDATE notes SET
                 block_count = (SELECT count(*) FROM blocks WHERE blocks.note_row = notes.note_row),
                 text_bytes = (SELECT coalesce(sum(length(CAST(text AS BLOB))), 0) FROM blocks
                     WHERE blocks.note_row = notes.note_row),
                 large_heading_count = (SELECT count(*) FROM blocks
                     WHERE blocks.note_row = notes.note_row AND kind = 1),
                 small_heading_count = (SELECT count(*) FROM blocks
                     WHERE blocks.note_row = notes.note_row AND kind = 2);
             DELETE FROM note_heights;
             UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL;
             DELETE FROM layout_environments;",
        )
        .expect("rebuilt");
    assert_eq!(counts(&connection), kept);
}

fn queued_rows(connection: &Connection) -> Vec<(i64, Vec<u8>, i64)> {
    let mut statement = connection
        .prepare(
            "SELECT content_kind, id, change_number FROM unsynced_changes ORDER BY change_number",
        )
        .expect("prepared");
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("read")
        .collect::<Result<_, _>>()
        .expect("rows")
}

#[test]
fn rebuilding_the_search_index_and_the_counts_queues_nothing() {
    let path = new_library();
    let mut asker = Asker::open(&path);
    asker
        .ask(StorageRequest::Save(Box::new(notebook_save(2, 3))))
        .expect("saved");
    asker.close();

    let connection = Connection::open(&path).expect("the file opens");
    let before = queued_rows(&connection);
    assert_eq!(before.len(), 9);
    connection
        .execute_batch(
            "INSERT INTO block_search (block_search) VALUES ('rebuild');
             UPDATE notes SET
                 block_count = (SELECT count(*) FROM blocks WHERE blocks.note_row = notes.note_row),
                 text_bytes = (SELECT coalesce(sum(length(CAST(text AS BLOB))), 0) FROM blocks
                     WHERE blocks.note_row = notes.note_row);",
        )
        .expect("rebuilt");
    assert_eq!(queued_rows(&connection), before);
}
