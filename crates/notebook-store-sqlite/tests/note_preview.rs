use notebook_model::{NoteId, OrderKey, Time};
use notebook_store::{LaunchRequest, Save, StorageAnswer, StorageRequest};
use rusqlite::Connection;

use crate::support::{
    Asker, CREATED, ENVIRONMENT, block_id, new_library, note_blocks, note_id, note_to_put,
    notebook_save, notebook_to_put,
};

fn previews(asker: &mut Asker) -> Vec<(NoteId, Option<String>)> {
    let request = LaunchRequest {
        environment: ENVIRONMENT,
        blocks_before: 10,
        blocks_after: 10,
        now: Time::from_unix_millis(CREATED + 5000),
    };
    match asker.ask(StorageRequest::ReadAtLaunch(request)) {
        Ok(StorageAnswer::ReadAtLaunch(Some(notebook))) => notebook
            .notes
            .iter()
            .map(|note| (note.id, note.preview.clone()))
            .collect(),
        other => panic!("the launch read finds a notebook, not {other:?}"),
    }
}

fn save(asker: &mut Asker, save: Save) {
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

fn one_note(note: u32, texts: &[&str], first_block: u32) -> Save {
    Save {
        notebooks: vec![notebook_to_put()],
        notes: vec![note_to_put(note)],
        blocks: note_blocks(note, texts, first_block),
        ..Save::default()
    }
}

#[test]
fn a_note_preview_is_its_first_line_that_is_not_blank_trimmed_and_cut_at_60_characters() {
    let mut asker = Asker::open_new();
    let long = "é".repeat(70);
    save(
        &mut asker,
        one_note(0, &["", " \t", "  Groceries\u{a0} ", "Eggs"], 0),
    );
    save(&mut asker, one_note(1, &["\u{3000}", ""], 10));
    save(&mut asker, one_note(2, &[&long], 20));
    assert_eq!(
        previews(&mut asker),
        [
            (note_id(0), Some("Groceries".to_owned())),
            (note_id(1), None),
            (note_id(2), Some("é".repeat(60))),
        ]
    );
}

#[test]
fn a_note_preview_follows_a_block_added_changed_removed_and_moved_to_another_note() {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(2, 2));
    assert_eq!(
        previews(&mut asker),
        [
            (note_id(0), Some("note 0 block 0".to_owned())),
            (note_id(1), Some("note 1 block 0".to_owned())),
        ]
    );

    let first_key = notebook_save(2, 2).blocks[0].block.order_key().clone();
    let mut added = note_blocks(0, &["added first"], 9).remove(0);
    added.block = notebook_model::Block::new(notebook_model::BlockParts {
        order_key: OrderKey::between(None, Some(&first_key)),
        ..added.block.into_parts()
    })
    .expect("a block");
    save(
        &mut asker,
        Save {
            blocks: vec![added],
            ..Save::default()
        },
    );
    assert_eq!(previews(&mut asker)[0].1.as_deref(), Some("added first"));

    let mut changed = note_blocks(0, &["changed"], 9).remove(0);
    changed.block = notebook_model::Block::new(notebook_model::BlockParts {
        order_key: OrderKey::between(None, Some(&first_key)),
        ..changed.block.into_parts()
    })
    .expect("a block");
    save(
        &mut asker,
        Save {
            blocks: vec![changed],
            ..Save::default()
        },
    );
    assert_eq!(previews(&mut asker)[0].1.as_deref(), Some("changed"));

    save(
        &mut asker,
        Save {
            blocks_to_remove: vec![block_id(9)],
            ..Save::default()
        },
    );
    assert_eq!(previews(&mut asker)[0].1.as_deref(), Some("note 0 block 0"));

    let mut moved = notebook_save(2, 2).blocks.remove(0);
    moved.note = note_id(1);
    moved.block = notebook_model::Block::new(notebook_model::BlockParts {
        order_key: OrderKey::between(None, Some(notebook_save(2, 2).blocks[2].block.order_key())),
        ..moved.block.into_parts()
    })
    .expect("a block");
    save(
        &mut asker,
        Save {
            blocks: vec![moved],
            ..Save::default()
        },
    );
    assert_eq!(
        previews(&mut asker),
        [
            (note_id(0), Some("note 0 block 1".to_owned())),
            (note_id(1), Some("note 0 block 0".to_owned())),
        ]
    );
}

#[test]
fn the_whitespace_a_preview_trims_is_every_character_rust_calls_whitespace() {
    let path = new_library();
    Asker::open(&path).close();
    let connection = Connection::open(&path).expect("the file opens");
    let trigger: String = connection
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name = 'note_preview_after_block_added'",
            [],
            |row| row.get(0),
        )
        .expect("the trigger is there");
    let listed = trigger
        .split("char(")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .expect("the trigger lists its whitespace");
    let listed: Vec<u32> = listed
        .split(',')
        .map(|number| number.trim().parse().expect("a number"))
        .collect();
    let whitespace: Vec<u32> = (0..=u32::from(char::MAX))
        .filter_map(char::from_u32)
        .filter(|character| character.is_whitespace())
        .map(u32::from)
        .collect();
    assert_eq!(listed, whitespace);
}

#[test]
fn rebuilding_the_previews_from_blocks_gives_what_the_triggers_kept() {
    let path = new_library();
    let mut asker = Asker::open(&path);
    save(&mut asker, notebook_save(3, 2));
    save(&mut asker, one_note(3, &["  ", "\tlast note"], 30));
    asker.close();
    let connection = Connection::open(&path).expect("the file opens");
    let read = |connection: &Connection| -> Vec<Option<String>> {
        let mut statement = connection
            .prepare("SELECT preview FROM notes ORDER BY note_row")
            .expect("prepared");
        statement
            .query_map([], |row| row.get(0))
            .expect("read")
            .collect::<Result<_, _>>()
            .expect("rows")
    };
    let kept = read(&connection);
    assert_eq!(
        kept,
        [
            Some("note 0 block 0".to_owned()),
            Some("note 1 block 0".to_owned()),
            Some("note 2 block 0".to_owned()),
            Some("last note".to_owned()),
        ]
    );
    connection
        .execute_batch(
            "UPDATE notes SET preview = NULL;
             UPDATE notes SET preview = (SELECT substr(trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760,
                     8192, 8193, 8194, 8195, 8196, 8197, 8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287,
                     12288)), 1, 60) FROM blocks
                 WHERE blocks.note_row = notes.note_row AND trim(text, char(9, 10, 11, 12, 13, 32, 133, 160,
                     5760, 8192, 8193, 8194, 8195, 8196, 8197, 8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239,
                     8287, 12288)) <> ''
                 ORDER BY order_key LIMIT 1);",
        )
        .expect("rebuilt");
    assert_eq!(read(&connection), kept);
}
