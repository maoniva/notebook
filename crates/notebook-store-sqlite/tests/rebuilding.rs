use notebook_store::{Save, StorageRequest};
use rusqlite::Connection;

use crate::support::{Asker, block_id, new_library_path, note_blocks, notebook_save};

fn counts(connection: &Connection) -> Vec<(i64, i64)> {
    let mut statement = connection
        .prepare("SELECT block_count, text_bytes FROM notes ORDER BY note_row")
        .expect("prepared");
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("read")
        .collect::<Result<_, _>>()
        .expect("rows")
}

#[test]
fn the_values_kept_by_triggers_are_what_rebuilding_from_blocks_gives() {
    let path = new_library_path();
    let mut asker = Asker::open(&path);
    let mut changes = notebook_save(0, 0);
    changes.blocks = note_blocks(1, &["é", "a longer text than before"], 4);
    changes.blocks_to_remove = vec![block_id(7)];
    for save in [notebook_save(3, 4), changes, Save::default()] {
        asker
            .ask(StorageRequest::Save(Box::new(save)))
            .expect("saved");
    }
    asker.close();

    let connection = Connection::open(&path).expect("the file opens");
    let kept = counts(&connection);
    assert_eq!(kept, [(4, 56), (3, 41), (4, 56)]);
    connection
        .execute_batch(
            "UPDATE notes SET
                 block_count = (SELECT count(*) FROM blocks WHERE blocks.note_row = notes.note_row),
                 text_bytes = (SELECT coalesce(sum(length(CAST(text AS BLOB))), 0) FROM blocks
                     WHERE blocks.note_row = notes.note_row);
             DELETE FROM note_heights;
             UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL;
             DELETE FROM layout_environments;",
        )
        .expect("rebuilt");
    assert_eq!(counts(&connection), kept);
}
