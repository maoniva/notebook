use std::ops::Range;

use notebook_model::{NoteId, NoteOrder, NotebookId, TextOffset, Time};
use notebook_store::{
    NoteToPut, NotebookToPut, Save, SearchHit, SearchRequest, StorageAnswer, StorageRequest,
};

use crate::support::{
    Asker, CREATED, block_id, fixed_id, note_blocks, note_id, note_to_put, notebook_id,
    notebook_to_put,
};

fn save(asker: &mut Asker, save: Save) {
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

fn notes(notes: &[(u32, &[&str])]) -> Save {
    let mut save = Save {
        notebooks: vec![notebook_to_put()],
        ..Save::default()
    };
    for (note, texts) in notes {
        save.notes.push(note_to_put(*note));
        save.blocks.extend(note_blocks(*note, texts, note * 10));
    }
    save
}

fn search(asker: &mut Asker, text: &str) -> Vec<SearchHit> {
    search_in(asker, text, notebook_id(), NoteOrder::Created)
}

fn search_in(
    asker: &mut Asker,
    text: &str,
    notebook: NotebookId,
    note_order: NoteOrder,
) -> Vec<SearchHit> {
    let request = SearchRequest {
        text: text.to_owned(),
        notebook,
        note_order,
    };
    match asker.ask(StorageRequest::Search(request)) {
        Ok(StorageAnswer::SearchHits(hits)) => hits,
        other => panic!("the search answers with hits, not {other:?}"),
    }
}

fn range(text: &str, start: usize, end: usize) -> Range<TextOffset> {
    TextOffset::new(text, start).expect("an offset")..TextOffset::new(text, end).expect("an offset")
}

#[test]
fn a_word_typed_in_part_finds_the_notes_whose_words_start_with_it_and_where_in_the_note_and_block()
{
    let mut asker = Asker::open_new();
    save(
        &mut asker,
        notes(&[
            (0, &["Shopping", "Call the dentist"]),
            (1, &["Nothing here"]),
            (2, &["Dentists and dents"]),
        ]),
    );
    let first = "Call the dentist";
    let third = "Dentists and dents";
    assert_eq!(
        search(&mut asker, "dent"),
        [
            SearchHit {
                note: note_id(0),
                block: block_id(1),
                text: first.to_owned(),
                order: 1,
                found_words: vec![range(first, 9, 16)],
            },
            SearchHit {
                note: note_id(2),
                block: block_id(20),
                text: third.to_owned(),
                order: 0,
                found_words: vec![range(third, 0, 8), range(third, 13, 18)],
            },
        ]
    );
}

fn found_notes(hits: &[SearchHit]) -> Vec<NoteId> {
    hits.iter().map(|hit| hit.note).collect()
}

#[test]
fn every_word_typed_must_be_in_the_note_and_the_hit_is_the_first_block_holding_any_of_them() {
    let mut asker = Asker::open_new();
    save(
        &mut asker,
        notes(&[
            (0, &["Intro", "the morning walk", "then the dentist"]),
            (1, &["dentist only"]),
            (2, &["Morning dentist"]),
        ]),
    );
    let hits = search(&mut asker, "dent, morning!");
    assert_eq!(found_notes(&hits), [note_id(0), note_id(2)]);
    assert_eq!(hits[0].block, block_id(1));
    assert_eq!(hits[0].order, 1);
    assert_eq!(hits[0].found_words, [range("the morning walk", 4, 11)]);
    assert_eq!(
        hits[1].found_words,
        [
            range("Morning dentist", 0, 7),
            range("Morning dentist", 8, 15)
        ]
    );
}

#[test]
fn case_and_accents_are_ignored_both_in_what_is_typed_and_in_the_notes() {
    let mut asker = Asker::open_new();
    let text = "My RÉSUMÉ, sent";
    save(&mut asker, notes(&[(0, &[text]), (1, &["resumption"])]));
    let hits = search(&mut asker, "résumé");
    assert_eq!(found_notes(&hits), [note_id(0)]);
    assert_eq!(hits[0].found_words, [range(text, 3, 11)]);
    assert_eq!(
        found_notes(&search(&mut asker, "RESU")),
        [note_id(0), note_id(1)]
    );
}

#[test]
fn text_with_no_letter_or_digit_finds_nothing_and_a_word_no_note_holds_finds_nothing() {
    let mut asker = Asker::open_new();
    save(&mut asker, notes(&[(0, &["Anything at all"])]));
    assert_eq!(search(&mut asker, " -- \"* ' "), []);
    assert_eq!(search(&mut asker, "zebra"), []);
    assert_eq!(found_notes(&search(&mut asker, "\"any")), [note_id(0)]);
}

#[test]
fn the_hits_come_in_the_note_order_asked_for() {
    let mut asker = Asker::open_new();
    let mut save_notes = notes(&[(0, &["apple"]), (1, &["apple pie"]), (2, &["apples"])]);
    save_notes.notes[0].modified = Time::from_unix_millis(CREATED + 9000);
    save(&mut asker, save_notes);
    assert_eq!(
        found_notes(&search_in(
            &mut asker,
            "apple",
            notebook_id(),
            NoteOrder::Modified
        )),
        [note_id(1), note_id(2), note_id(0)]
    );
}

#[test]
fn a_search_finds_at_most_the_first_hundred_notes_in_the_note_order() {
    let mut asker = Asker::open_new();
    let texts: Vec<(u32, &[&str])> = (0..101).map(|note| (note, &["pear"][..])).collect();
    save(&mut asker, notes(&texts));
    let found = found_notes(&search(&mut asker, "pear"));
    assert_eq!(found.len(), 100);
    assert_eq!(found.first(), Some(&note_id(0)));
    assert_eq!(found.last(), Some(&note_id(99)));
}

#[test]
fn notes_of_other_notebooks_and_deleted_notes_are_left_out() {
    let mut asker = Asker::open_new();
    let other_notebook = NotebookId::new(fixed_id(1, 1));
    let mut save_notes = notes(&[(0, &["kept plum"]), (1, &["deleted plum"])]);
    save_notes.notebooks.push(NotebookToPut {
        id: other_notebook,
        name: "Work".to_owned(),
        created: Time::from_unix_millis(CREATED),
    });
    save_notes.notes.push(NoteToPut {
        notebook: other_notebook,
        ..note_to_put(2)
    });
    save_notes.blocks.extend(note_blocks(2, &["work plum"], 20));
    save(&mut asker, save_notes);
    let mut deleted = note_to_put(1);
    deleted.deleted = Some(Time::from_unix_millis(CREATED + 5000));
    save(
        &mut asker,
        Save {
            notes: vec![deleted],
            ..Save::default()
        },
    );
    assert_eq!(found_notes(&search(&mut asker, "plum")), [note_id(0)]);
    assert_eq!(
        found_notes(&search_in(
            &mut asker,
            "plum",
            other_notebook,
            NoteOrder::Created
        )),
        [note_id(2)]
    );
}

#[test]
fn a_block_saved_with_new_text_is_found_by_it_and_no_longer_by_its_old_and_a_removed_one_not_at_all()
 {
    let mut asker = Asker::open_new();
    save(&mut asker, notes(&[(0, &["old words", "gone soon"])]));
    let mut changes = notes(&[(0, &["new words"])]);
    changes.blocks_to_remove = vec![block_id(1)];
    save(&mut asker, changes);
    assert_eq!(search(&mut asker, "old"), []);
    assert_eq!(search(&mut asker, "gone"), []);
    assert_eq!(found_notes(&search(&mut asker, "new")), [note_id(0)]);
    assert_eq!(found_notes(&search(&mut asker, "words")), [note_id(0)]);
}

#[test]
fn a_block_holding_the_marks_search_uses_is_found_with_no_ranges() {
    let mut asker = Asker::open_new();
    let text = "odd mark\u{FDD1} text";
    save(&mut asker, notes(&[(0, &[text])]));
    let hits = search(&mut asker, "mark");
    assert_eq!(found_notes(&hits), [note_id(0)]);
    assert_eq!(hits[0].found_words, []);
}

#[test]
fn a_search_keeps_only_the_first_eight_words_typed() {
    let mut asker = Asker::open_new();
    save(
        &mut asker,
        notes(&[
            (
                0,
                &["alpha bravo charlie delta echo foxtrot golf hotel india"],
            ),
            (1, &["alpha bravo charlie delta echo foxtrot golf hotel"]),
            (2, &["alpha bravo charlie delta echo foxtrot golf india"]),
        ]),
    );
    let hits = search(
        &mut asker,
        "alpha bravo charlie delta echo foxtrot golf hotel india",
    );
    assert_eq!(found_notes(&hits), [note_id(0), note_id(1)]);
}
