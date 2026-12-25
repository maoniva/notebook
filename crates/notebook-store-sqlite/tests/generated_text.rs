use std::path::Path;

use notebook_model::{
    Alt, AltState, Annotation, AnnotationData, DatePart, GenerationTextOffset, GivenDatePart, Kind,
    Reading, SettledDatePart, Source, TextOffset, Time, WrittenDateAnnotation,
};
use notebook_store::{
    Content, ContentId, NoteBlock, NotePart, NoteRequest, PartTransaction, RemoteChange,
    RemoteChangeReceipt, RemoteItem, Save, StorageAnswer, StorageRequest, StoreError,
};
use rusqlite::Connection;

use crate::support::{
    Asker, ScratchLibrary, block_id, changed_block, new_library, note_id, notebook_save, queued,
    worked_block, worked_generation,
};

const WORKED_SOURCES: &str = "00000000180000000190a4b26c007000800000000000001000000000";
const WORKED_DATE: &str = "000000000900000002101106e807101106e807";
const WORKED_ALT: &str = "0f000000140000000100000190a4b26c00700080000000000000100f000000140000000\
                          3ff0500717569636b57050071756965740a0500717569726b";
const WORKED_ALT_START: usize = 19;

fn bytes_of(hexadecimal: &str) -> Vec<u8> {
    let digits = hexadecimal.as_bytes();
    digits
        .chunks(2)
        .map(|pair| {
            let pair = std::str::from_utf8(pair).expect("two digits");
            u8::from_str_radix(pair, 16).expect("a byte")
        })
        .collect()
}

fn save_blocks(asker: &mut Asker, blocks: Vec<NoteBlock>) {
    let save = Save {
        blocks,
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

fn library_with(block: &NoteBlock) -> ScratchLibrary {
    let path = new_library();
    let mut asker = Asker::open(&path);
    let mut save = notebook_save(1, 2);
    save.blocks[0] = block.clone();
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
    asker.close();
    path
}

fn stored_bytes(path: &Path, block: u32) -> (Vec<u8>, Vec<u8>) {
    Connection::open(path)
        .expect("the file opens")
        .query_row(
            "SELECT sources, annotations FROM blocks WHERE id = ?1",
            [block_id(block).id().to_bytes()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("the block's row")
}

fn read_first_block(path: &Path) -> Result<NoteBlock, StoreError> {
    let mut asker = Asker::open(path);
    let request = NoteRequest {
        note: note_id(0),
        part: NotePart::First(1),
    };
    match asker.ask(StorageRequest::ReadNote(request))? {
        StorageAnswer::Blocks(mut read) => Ok(read.blocks.remove(0)),
        other => panic!("the note's blocks are read, not {other:?}"),
    }
}

fn worked_text_offset(byte: usize) -> TextOffset {
    TextOffset::new("June 17th: the quick fox", byte).expect("a text offset")
}

#[test]
fn the_worked_block_is_stored_as_the_design_notes_bytes_and_read_back() {
    let path = library_with(&worked_block());
    let (sources, annotations) = stored_bytes(&path, 0);
    assert_eq!(sources, bytes_of(WORKED_SOURCES));
    assert_eq!(sources.len(), 28);
    let (date, alt) = annotations.split_at(WORKED_ALT_START);
    assert_eq!(date, bytes_of(WORKED_DATE));
    assert_eq!(alt, bytes_of(WORKED_ALT));
    assert_eq!(alt.len(), 60);
    assert_eq!(annotations.len(), 79);
    assert_eq!(read_first_block(&path), Ok(worked_block()));
}

#[test]
fn a_date_with_its_year_resolved_keeps_the_year_the_generation_gave() {
    let resolved = changed_block(worked_block(), |parts| {
        let AnnotationData::WrittenDateAnnotation(date) = &mut parts.annotations[0].data else {
            panic!("the date is first");
        };
        date.year.settled = Some(SettledDatePart::Resolved(2025));
    });
    let path = library_with(&resolved);
    let (_, annotations) = stored_bytes(&path, 0);
    assert_eq!(
        annotations[..WORKED_ALT_START],
        bytes_of("000000000900000002201106e907101106e807")
    );
    assert_eq!(read_first_block(&path), Ok(resolved));
}

#[test]
fn an_alt_resolved_to_another_reading_is_stored_with_its_time_and_no_source_under_it() {
    let text = "June 17th: the quiet fox";
    let chosen = changed_block(worked_block(), |parts| {
        text.clone_into(&mut parts.text);
        let whole = parts.sources[0];
        parts.sources = vec![
            Source {
                end: worked_text_offset(15),
                ..whole
            },
            Source {
                start: worked_text_offset(20),
                generation_start: GenerationTextOffset::new(20),
                ..whole
            },
        ];
        let AnnotationData::Alt(alt) = &mut parts.annotations[1].data else {
            panic!("the alt is second");
        };
        alt.state = AltState::Resolved(Time::from_unix_millis(1_795_392_000_000));
    });
    let path = library_with(&chosen);
    let (sources, annotations) = stored_bytes(&path, 0);
    assert_eq!(
        sources,
        bytes_of(
            "000000000f0000000190a4b26c007000800000000000001000000000\
             14000000180000000190a4b26c007000800000000000001014000000"
        )
    );
    assert_eq!(annotations.len(), 87);
    assert_eq!(
        annotations[WORKED_ALT_START + 9..WORKED_ALT_START + 19],
        bytes_of("000100d0b305a2010000")
    );
    assert_eq!(read_first_block(&path), Ok(chosen));
}

#[test]
fn every_state_of_an_alt_and_of_a_date_part_reads_back_as_it_was_saved() {
    let alt = |start, end, made_by_correction, state, readings| Annotation {
        start: worked_text_offset(start),
        end: worked_text_offset(end),
        data: AnnotationData::Alt(Alt {
            made_by_correction,
            state,
            generation: worked_generation(),
            generation_start: GenerationTextOffset::new(70_000),
            generation_end: GenerationTextOffset::new(70_004),
            readings,
        }),
    };
    let reading = |text: &str, confidence| Reading {
        text: text.to_owned(),
        confidence,
    };
    let time = Time::from_unix_millis(-5);
    let block = changed_block(worked_block(), |parts| {
        parts.kind = Kind::Dash;
        parts.annotations = vec![
            Annotation {
                start: worked_text_offset(0),
                end: worked_text_offset(9),
                data: AnnotationData::WrittenDateAnnotation(WrittenDateAnnotation {
                    day: DatePart {
                        given: GivenDatePart::Shown(17),
                        settled: Some(SettledDatePart::Resolved(18)),
                    },
                    month: DatePart {
                        given: GivenDatePart::Guessed(None),
                        settled: Some(SettledDatePart::AutoResolved(12)),
                    },
                    year: DatePart::as_given(GivenDatePart::Guessed(None)),
                }),
            },
            alt(
                9,
                9,
                false,
                AltState::AutoResolved(time),
                vec![reading("was", None), reading("", Some(100))],
            ),
            alt(
                11,
                14,
                true,
                AltState::Resolved(time),
                vec![reading("thé", None)],
            ),
            alt(
                15,
                20,
                false,
                AltState::Unresolved,
                vec![reading("quick", Some(0))],
            ),
        ];
    });
    assert_eq!(read_first_block(&library_with(&block)), Ok(block));
}

#[test]
fn a_block_with_neither_holds_two_empty_values() {
    let path = library_with(&worked_block());
    assert_eq!(stored_bytes(&path, 1), (Vec::new(), Vec::new()));
}

fn first_block_read_with(sources: &[u8], annotations: &[u8]) -> Result<NoteBlock, StoreError> {
    let path = library_with(&worked_block());
    Connection::open(&path)
        .expect("the file opens")
        .execute(
            "UPDATE blocks SET sources = ?1, annotations = ?2 WHERE id = ?3",
            (sources, annotations, block_id(0).id().to_bytes()),
        )
        .expect("the row changes");
    read_first_block(&path)
}

fn refusal_with_worked_annotations_changed(changes: &[(usize, u8)]) -> String {
    let mut annotations = bytes_of(WORKED_DATE);
    annotations.extend(bytes_of(WORKED_ALT));
    for &(place, byte) in changes {
        annotations[place] = byte;
    }
    refusal(first_block_read_with(
        &bytes_of(WORKED_SOURCES),
        &annotations,
    ))
}

fn refusal(read: Result<NoteBlock, StoreError>) -> String {
    match read {
        Err(StoreError::BadRow(reason)) => reason,
        other => panic!("the row is refused, not read as {other:?}"),
    }
}

#[test]
fn annotations_whose_bytes_name_an_unknown_kind_flag_or_state_are_refused() {
    for (place, byte, reason) in [
        (8, 3, "an annotation of the unknown kind 3"),
        (
            WORKED_ALT_START + 8,
            0,
            "an annotation of the unknown kind 0",
        ),
        (WORKED_ALT_START + 9, 2, "an alt with the unknown flags 2"),
        (WORKED_ALT_START + 10, 3, "an alt in the unknown state 3"),
        (9, 0x50, "a date whose states hold a bit that names none"),
        (14, 0x50, "a date whose states hold a bit that names none"),
    ] {
        assert_eq!(
            refusal_with_worked_annotations_changed(&[(place, byte)]),
            reason
        );
    }
}

#[test]
fn a_part_the_generation_gave_as_settled_is_refused() {
    assert_eq!(
        refusal_with_worked_annotations_changed(&[(14, 0x20)]),
        "a date part the generation gave as resolved or auto-resolved"
    );
}

#[test]
fn a_shown_part_given_with_no_value_is_refused() {
    assert_eq!(
        refusal_with_worked_annotations_changed(&[(10, 0), (15, 0)]),
        "a shown date part with no value"
    );
}

#[test]
fn a_part_not_settled_that_differs_from_what_the_generation_gave_is_refused() {
    let reason = "a date part that is not settled and not as the generation gave it";
    let another_day = [(10, 18)];
    let shown_for_guessed = [(9, 0x00)];
    let guessed_for_shown = [(9, 0x11)];
    for changes in [another_day, shown_for_guessed, guessed_for_shown] {
        assert_eq!(refusal_with_worked_annotations_changed(&changes), reason);
    }
}

#[test]
fn a_settled_part_with_no_value_is_refused() {
    for state in [0x20, 0x30] {
        assert_eq!(
            refusal_with_worked_annotations_changed(&[(9, state), (12, 0), (13, 0)]),
            "a settled date part with no value"
        );
    }
}

#[test]
fn annotations_that_end_inside_a_record_are_refused() {
    let mut annotations = bytes_of(WORKED_DATE);
    annotations.extend(bytes_of(WORKED_ALT));
    for length in [1, 18, 28, 45, 55, 78] {
        assert_eq!(
            refusal(first_block_read_with(&[], &annotations[..length])),
            "the annotations end inside a record",
            "{length} bytes"
        );
    }
}

#[test]
fn a_row_whose_sources_or_annotations_break_the_canonical_form_is_refused_with_the_rule() {
    let mut past_the_text = bytes_of(WORKED_SOURCES);
    past_the_text[4] = 25;
    assert_eq!(
        refusal(first_block_read_with(&past_the_text, &[])),
        "byte 25 is past the end of the text"
    );
    let twice = [bytes_of(WORKED_SOURCES), bytes_of(WORKED_SOURCES)].concat();
    assert_eq!(
        refusal(first_block_read_with(&twice, &[])),
        "a block's sources must be in order and apart"
    );
    assert_eq!(
        refusal_with_worked_annotations_changed(&[(WORKED_ALT_START + 44, 101)]),
        "a reading's confidence is at most 100 per cent"
    );
}

#[test]
fn a_reading_that_is_not_utf_8_is_refused() {
    assert_eq!(
        refusal_with_worked_annotations_changed(&[(WORKED_ALT_START + 39, 0xff)]),
        "a reading's text is not UTF-8"
    );
}

#[test]
fn the_table_refuses_sources_that_are_not_whole_records() {
    let path = library_with(&worked_block());
    let refused = Connection::open(&path)
        .expect("the file opens")
        .execute("UPDATE blocks SET sources = zeroblob(27)", []);
    assert_eq!(
        refused.expect_err("the row is refused").to_string(),
        "CHECK constraint failed: length(sources) % 28 = 0"
    );
}

#[test]
fn a_change_to_the_sources_or_the_annotations_alone_queues_the_block_and_the_same_save_again_does_not()
 {
    let mut asker = Asker::open(&library_with(&worked_block()));
    let block = ContentId::Block(block_id(0));
    let without_the_alt = changed_block(worked_block(), |parts| {
        parts.annotations.truncate(1);
    });
    let without_sources = changed_block(without_the_alt.clone(), |parts| parts.sources.clear());
    let queued_as = |asker: &Asker| {
        let place = queued(asker).into_iter().find(|(id, _)| *id == block);
        place.map(|(_, number)| number)
    };
    assert_eq!(queued_as(&asker), Some(3));
    for (saved, number) in [
        (&without_the_alt, 5),
        (&without_the_alt, 5),
        (&without_sources, 6),
        (&without_sources, 6),
    ] {
        save_blocks(&mut asker, vec![saved.clone()]);
        assert_eq!(queued_as(&asker), Some(number));
    }
}

struct EmptyReceipt;

impl RemoteChangeReceipt for EmptyReceipt {
    fn run(
        &mut self,
        _transaction: &mut PartTransaction<'_>,
        _written: &[ContentId],
    ) -> Result<(), StoreError> {
        Ok(())
    }
}

#[test]
fn a_remote_change_writes_a_blocks_sources_and_annotations() {
    let path = new_library();
    let mut asker = Asker::open(&path);
    let mut save = notebook_save(1, 1);
    save.blocks.clear();
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
    let item = RemoteItem {
        id: ContentId::Block(block_id(0)),
        value: Some(Content::Block(worked_block())),
        read_change_number: None,
        stays_queued: false,
        written_with_next: false,
    };
    let change = RemoteChange {
        items: vec![item],
        receipt: Box::new(EmptyReceipt),
    };
    assert!(matches!(
        asker.ask(StorageRequest::ApplyRemoteChange(Box::new(change))),
        Ok(StorageAnswer::RemoteChangeWritten(_))
    ));
    asker.close();
    assert_eq!(read_first_block(&path), Ok(worked_block()));
}
