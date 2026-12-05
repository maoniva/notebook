use notebook_model::{Block, BlockId, Kind, NoteId, NoteOrder};
use notebook_store::{NoteBlock, Save, SearchRequest, StorageAnswer, StorageRequest};
use rusqlite::Connection;

use crate::support::{
    Asker, block_id, new_library, note_blocks, note_id, note_to_put, notebook_id, notebook_save,
};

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

const REBUILDING_EVERY_VALUE: &str = "INSERT INTO block_search (block_search) VALUES ('rebuild');
    UPDATE notes SET
        preview = (SELECT substr(trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195,
                8196, 8197, 8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)), 1, 60) FROM blocks
            WHERE blocks.note_row = notes.note_row AND trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192,
                8193, 8194, 8195, 8196, 8197, 8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)) <> ''
            ORDER BY order_key LIMIT 1),
        block_count = (SELECT count(*) FROM blocks WHERE blocks.note_row = notes.note_row),
        text_bytes = (SELECT coalesce(sum(length(CAST(text AS BLOB))), 0) FROM blocks
            WHERE blocks.note_row = notes.note_row),
        large_heading_count = (SELECT count(*) FROM blocks WHERE blocks.note_row = notes.note_row AND kind = 1),
        small_heading_count = (SELECT count(*) FROM blocks WHERE blocks.note_row = notes.note_row AND kind = 2);
    DELETE FROM note_heights;
    UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL;
    DELETE FROM layout_environments;";

fn found(asker: &mut Asker, text: &str) -> Vec<(NoteId, BlockId)> {
    let request = SearchRequest {
        text: text.to_owned(),
        notebook: notebook_id(),
        note_order: NoteOrder::Created,
    };
    match asker.ask(StorageRequest::Search(request)) {
        Ok(StorageAnswer::SearchHits(hits)) => {
            hits.into_iter().map(|hit| (hit.note, hit.block)).collect()
        }
        other => panic!("the search answers with hits, not {other:?}"),
    }
}

fn three_searches(asker: &mut Asker) -> [Vec<(NoteId, BlockId)>; 3] {
    ["harbour", "morning", "lights harbour"].map(|text| found(asker, text))
}

#[test]
fn a_search_finds_after_rebuilding_every_value_what_it_found_before() {
    let path = new_library();
    let mut asker = Asker::open(&path);
    let mut written = notebook_save(0, 0);
    let texts: [&[&str]; 3] = [
        &["Harbour lights", "a quiet morning"],
        &["morning tide"],
        &["lights out at the harbour"],
    ];
    for (note, texts) in (0..).zip(texts) {
        written.notes.push(note_to_put(note));
        written.blocks.extend(note_blocks(note, texts, note * 10));
    }
    asker
        .ask(StorageRequest::Save(Box::new(written)))
        .expect("saved");
    let found_before = three_searches(&mut asker);
    assert_eq!(
        found_before,
        [
            vec![(note_id(0), block_id(0)), (note_id(2), block_id(20))],
            vec![(note_id(0), block_id(1)), (note_id(1), block_id(10))],
            vec![(note_id(0), block_id(0)), (note_id(2), block_id(20))],
        ]
    );
    asker.close();

    Connection::open(&path)
        .expect("the file opens")
        .execute_batch(REBUILDING_EVERY_VALUE)
        .expect("rebuilt");
    let mut asker = Asker::open(&path);
    assert_eq!(three_searches(&mut asker), found_before);
}
