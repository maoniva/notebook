use notebook_merge::{
    MovedBlock, NamedNotebook, NoteFields, NotebookFields, merge_note, merge_notebook,
    moved_to_recently_deleted, order_key_clash, unique_notebook_names,
};
use notebook_model::{NotebookId, Time};

use crate::support::{block_id, id, key, sketch};

const START: i64 = 1_700_000_000_000;

const fn at(seconds: i64) -> Time {
    Time::from_unix_millis(START + seconds * 1000)
}

const fn note() -> NoteFields {
    NoteFields {
        notebook: NotebookId::new(id(0xb1)),
        created: at(0),
        modified: at(0),
        written: None,
        deleted: None,
    }
}

#[test]
fn a_note_keeps_the_later_modified_and_an_edit_wins_against_a_move_to_recently_deleted() {
    let local = NoteFields {
        modified: at(20),
        deleted: Some(at(5)),
        ..note()
    };
    let remote = NoteFields {
        modified: at(10),
        ..note()
    };
    assert_eq!(
        merge_note(Some(&note()), &local, &remote),
        NoteFields {
            modified: at(20),
            ..note()
        }
    );
}

#[test]
fn a_note_one_side_restored_and_the_other_deleted_again_is_restored() {
    let deleted = NoteFields {
        deleted: Some(at(1)),
        ..note()
    };
    let restored = NoteFields {
        deleted: None,
        ..deleted
    };
    let deleted_again = NoteFields {
        deleted: Some(at(9)),
        ..deleted
    };
    assert_eq!(
        merge_note(Some(&deleted), &restored, &deleted_again).deleted,
        None
    );
    assert_eq!(
        merge_note(Some(&deleted), &deleted_again, &restored).deleted,
        None
    );
}

#[test]
fn a_note_moved_to_recently_deleted_on_one_side_only_stays_there() {
    let local = NoteFields {
        deleted: Some(at(5)),
        ..note()
    };
    assert_eq!(merge_note(Some(&note()), &local, &note()), local);
    assert_eq!(merge_note(Some(&note()), &note(), &local), local);
}

#[test]
fn a_written_day_merges_three_ways_and_a_clash_takes_the_servers() {
    let base = NoteFields {
        written: Some(17_959),
        ..note()
    };
    let local = NoteFields {
        written: Some(18_356),
        ..note()
    };
    assert_eq!(merge_note(Some(&base), &local, &base).written, Some(18_356));
    let remote = NoteFields {
        written: None,
        ..note()
    };
    assert_eq!(merge_note(Some(&base), &local, &remote).written, None);
}

#[test]
fn a_notebook_renamed_on_one_side_takes_that_name_and_on_both_the_servers() {
    let named = |name: &str| NotebookFields {
        name: name.to_owned(),
        created: at(0),
    };
    assert_eq!(
        merge_notebook(Some(&named("Notes")), &named("Work"), &named("Notes")),
        named("Work")
    );
    assert_eq!(
        merge_notebook(Some(&named("Notes")), &named("Work"), &named("Home")),
        named("Home")
    );
}

fn notebook(last: u8, name: &str, seconds: i64) -> NamedNotebook {
    NamedNotebook {
        id: NotebookId::new(id(last)),
        name: name.to_owned(),
        created: at(seconds),
    }
}

#[test]
fn of_two_notebooks_of_one_name_the_later_is_numbered_without_regard_to_case() {
    assert_eq!(
        unique_notebook_names(&[notebook(2, "journal", 10), notebook(1, "Journal", 5)]),
        vec![(NotebookId::new(id(2)), "journal 2".to_owned())]
    );
}

#[test]
fn names_alike_only_outside_the_letters_a_to_z_are_both_kept_unnumbered() {
    assert_eq!(
        unique_notebook_names(&[notebook(1, "Élan", 5), notebook(2, "élan", 10)]),
        vec![]
    );
}

#[test]
fn a_numbered_name_skips_the_numbers_other_notebooks_hold() {
    assert_eq!(
        unique_notebook_names(&[
            notebook(1, "Journal", 5),
            notebook(2, "Journal 2", 1),
            notebook(3, "Journal", 10),
            notebook(4, "Journal", 10),
        ]),
        vec![
            (NotebookId::new(id(3)), "Journal 3".to_owned()),
            (NotebookId::new(id(4)), "Journal 4".to_owned()),
        ]
    );
}

#[test]
fn of_two_blocks_at_one_order_key_the_smaller_id_keeps_it() {
    assert_eq!(
        order_key_clash(block_id(2), block_id(7), &key(&[0x80]), Some(&key(&[0x90]))),
        MovedBlock {
            id: block_id(7),
            order_key: key(&[0x88]),
        }
    );
    assert_eq!(
        order_key_clash(block_id(7), block_id(2), &key(&[0x80]), None),
        MovedBlock {
            id: block_id(7),
            order_key: key(&[0x81]),
        }
    );
    let moved = order_key_clash(block_id(2), block_id(7), &key(&[0x80]), None);
    assert_eq!(
        moved.applied_to(&sketch("seven").at(&[0x80]).block_with_id(block_id(7)).block),
        sketch("seven").at(&[0x81]).block_with_id(block_id(7)).block
    );
}

#[test]
fn a_note_with_no_base_takes_the_servers_value_of_each_field_that_differs() {
    let local = NoteFields {
        notebook: NotebookId::new(id(0xb2)),
        written: Some(18_356),
        deleted: Some(at(5)),
        ..note()
    };
    let remote = NoteFields {
        notebook: NotebookId::new(id(0xb3)),
        written: Some(17_959),
        ..note()
    };
    assert_eq!(merge_note(None, &local, &remote), remote);
    let deleted_remote = NoteFields {
        deleted: Some(at(5)),
        ..note()
    };
    assert_eq!(merge_note(None, &note(), &deleted_remote), deleted_remote);
}

#[test]
fn a_notebook_with_no_base_takes_the_servers_name() {
    let named = |name: &str| NotebookFields {
        name: name.to_owned(),
        created: at(0),
    };
    assert_eq!(
        merge_notebook(None, &named("Work"), &named("Home")),
        named("Home")
    );
}

const DELETED_STATE_TABLE: [(&str, &str, &str, &str); 31] = [
    ("-", "-", "-", "-"),
    ("-", "- edited", "- edited", "-"),
    ("-", "t1", "-", "t1"),
    ("-", "-", "t1", "t1"),
    ("-", "t1 edited", "-", "t1"),
    ("-", "t1", "- edited", "-"),
    ("-", "- edited", "t1", "-"),
    ("-", "t1 edited", "- edited", "-"),
    ("-", "- edited", "t1 edited", "-"),
    ("-", "t1", "t1 edited", "t1"),
    ("-", "t1", "t2", "t2"),
    ("-", "t2 edited", "t1 edited", "t1"),
    ("t1", "t1", "t1", "t1"),
    ("t1", "t1 edited", "t1 edited", "t1"),
    ("t1", "-", "t1", "-"),
    ("t1", "t1", "-", "-"),
    ("t1", "-", "t1 edited", "-"),
    ("t1", "t1 edited", "-", "-"),
    ("t1", "-", "- edited", "-"),
    ("t1", "-", "t2", "-"),
    ("t1", "t2", "-", "-"),
    ("t1", "- edited", "t2 edited", "-"),
    ("t1", "t2 edited", "- edited", "-"),
    ("t1", "t2", "t1", "t2"),
    ("t1", "t1", "t2", "t2"),
    ("t1", "t2", "t1 edited", "t2"),
    ("t1", "t1 edited", "t2", "t2"),
    ("t1", "t2 edited", "t2", "t2"),
    ("t2", "t1", "t2 edited", "t1"),
    ("t2", "t2 edited", "t1", "t1"),
    ("t2", "-", "t1", "-"),
];

fn deleted_state(cell: &str) -> Option<Time> {
    match cell.trim_end_matches(" edited") {
        "-" => None,
        "t1" => Some(at(1)),
        "t2" => Some(at(2)),
        other => panic!("a deleted state: {other}"),
    }
}

fn note_of_row(cell: &str, modified_when_edited: i64) -> NoteFields {
    NoteFields {
        deleted: deleted_state(cell),
        modified: if cell.ends_with(" edited") {
            at(modified_when_edited)
        } else {
            at(0)
        },
        ..note()
    }
}

#[test]
fn a_notes_deleted_state_merges_as_the_table_of_the_design_note_says() {
    for (base, local, remote, merged) in DELETED_STATE_TABLE {
        assert_eq!(
            merge_note(
                Some(&note_of_row(base, 0)),
                &note_of_row(local, 10),
                &note_of_row(remote, 20)
            )
            .deleted,
            deleted_state(merged),
            "base {base}, local {local}, remote {remote}"
        );
    }
}

#[test]
fn a_note_was_moved_to_recently_deleted_when_its_deleted_time_is_new() {
    let deleted_at = |seconds| NoteFields {
        deleted: Some(at(seconds)),
        ..note()
    };
    assert!(moved_to_recently_deleted(&note(), &deleted_at(1)));
    assert!(moved_to_recently_deleted(&deleted_at(1), &deleted_at(2)));
    assert!(!moved_to_recently_deleted(&deleted_at(1), &deleted_at(1)));
    assert!(!moved_to_recently_deleted(&deleted_at(1), &note()));
}
