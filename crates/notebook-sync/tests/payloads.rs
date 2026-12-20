use notebook_model::{
    Block, BlockId, BlockParts, Formats, Id, Indent, Kind, NoteBlock, NoteId, NotebookId, OrderKey,
    Span, TextOffset, Time,
};
use notebook_store::{Content, ContentId, NoteToPut, NotebookToPut};
use notebook_sync::{PayloadProblem, content_from_payload, payload};
use proptest::prelude::*;

fn hex(text: &str) -> Vec<u8> {
    let digits: Vec<u8> = text
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).expect("ascii"), 16).expect("hex"))
        .collect()
}

fn id(text: &str) -> Id {
    Id::from_bytes(hex(&text.replace('-', "")).try_into().expect("16 bytes"))
}

const JOURNAL_CREATED: i64 = 1_795_392_000_000;
const JOURNAL_PAYLOAD: &str = "01 00d0b305a2010000 07000000 4a6f75726e616c";
const NOTE_PAYLOAD: &str =
    "01 0190a4b26c0070008000000000000003 00d0b305a2010000 60bab405a2010000 01 2b510000";
const BLOCK_PAYLOAD: &str = "01 0190a4b26c0070008000000000000002 00 00 00 0100 80 0b000000 \
     48656c6c6f20776f726c64 09000000 000000000500000001";

fn journal() -> (ContentId, Content) {
    let notebook = NotebookId::new(id("0190a4b2-6c00-7000-8000-000000000003"));
    (
        ContentId::Notebook(notebook),
        Content::Notebook(NotebookToPut {
            id: notebook,
            name: "Journal".to_owned(),
            created: Time::from_unix_millis(JOURNAL_CREATED),
        }),
    )
}

fn written_note() -> (ContentId, Content) {
    let note = NoteId::new(id("0190a4b2-6c00-7000-8000-000000000002"));
    (
        ContentId::Note(note),
        Content::Note(NoteToPut {
            id: note,
            notebook: NotebookId::new(id("0190a4b2-6c00-7000-8000-000000000003")),
            created: Time::from_unix_millis(JOURNAL_CREATED),
            modified: Time::from_unix_millis(JOURNAL_CREATED + 60_000),
            written: Some(20_779),
            deleted: None,
        }),
    )
}

fn hello_block() -> (ContentId, Content) {
    let block = BlockId::new(id("0190a4b2-6c00-7000-8000-000000000001"));
    let text = "Hello world";
    (
        ContentId::Block(block),
        Content::Block(NoteBlock {
            note: NoteId::new(id("0190a4b2-6c00-7000-8000-000000000002")),
            block: Block::new(BlockParts {
                id: block,
                order_key: OrderKey::from_bytes(vec![0x80]).expect("a key"),
                kind: Kind::Body,
                indent: Indent::new(0).expect("an indent"),
                text: text.to_owned(),
                spans: vec![Span {
                    start: TextOffset::START,
                    end: TextOffset::new(text, 5).expect("an offset"),
                    formats: Formats::BOLD,
                }],
            })
            .expect("a block"),
        }),
    )
}

#[test]
fn the_design_notes_notebook_payload_is_its_20_bytes() {
    let (id, notebook) = journal();
    assert_eq!(payload(&notebook), hex(JOURNAL_PAYLOAD));
    assert_eq!(payload(&notebook).len(), 20);
    assert_eq!(
        content_from_payload(id, &hex(JOURNAL_PAYLOAD)),
        Ok(notebook)
    );
}

#[test]
fn the_design_notes_note_payload_is_its_38_bytes() {
    let (id, note) = written_note();
    assert_eq!(payload(&note), hex(NOTE_PAYLOAD));
    assert_eq!(payload(&note).len(), 38);
    assert_eq!(content_from_payload(id, &hex(NOTE_PAYLOAD)), Ok(note));
}

#[test]
fn the_design_notes_block_payload_is_its_51_bytes() {
    let (id, block) = hello_block();
    assert_eq!(payload(&block), hex(BLOCK_PAYLOAD));
    assert_eq!(payload(&block).len(), 51);
    assert_eq!(content_from_payload(id, &hex(BLOCK_PAYLOAD)), Ok(block));
}

#[test]
fn a_deleted_note_without_a_written_day_carries_only_its_deleted_time() {
    let (id, Content::Note(mut note)) = written_note() else {
        unreachable!()
    };
    note.written = None;
    note.deleted = Some(Time::from_unix_millis(JOURNAL_CREATED + 1));
    let bytes = payload(&Content::Note(note));
    assert_eq!(
        bytes,
        hex(
            "01 0190a4b26c0070008000000000000003 00d0b305a2010000 60bab405a2010000 02 01d0b305a2010000"
        )
    );
    assert_eq!(content_from_payload(id, &bytes), Ok(Content::Note(note)));
}

#[test]
fn a_line_break_an_older_build_kept_in_a_block_payload_reads_as_a_space() {
    let (id, block) = hello_block();
    let older = hex(
        "01 0190a4b26c0070008000000000000002 00 00 00 0100 80 0d000000 \
         48656c6c6f e280a8 776f726c64 09000000 000000000500000001",
    );
    assert_eq!(content_from_payload(id, &older), Ok(block));
}

fn unreadable(id: ContentId, bytes: &[u8]) -> bool {
    matches!(
        content_from_payload(id, bytes),
        Err(PayloadProblem::Unreadable(_))
    )
}

fn with_byte(text: &str, at: usize, byte: u8) -> Vec<u8> {
    let mut bytes = hex(text);
    bytes[at] = byte;
    bytes
}

#[test]
fn a_notebook_payload_that_breaks_a_rule_is_unreadable() {
    let (notebook, _) = journal();
    for bytes in [
        Vec::new(),
        with_byte(JOURNAL_PAYLOAD, 0, 0),
        [hex(JOURNAL_PAYLOAD), vec![0]].concat(),
        hex(JOURNAL_PAYLOAD)[..19].to_vec(),
        hex("01 00d0b305a2010000 01000000 20"),
        hex("01 00d0b305a2010000 02000000 c328"),
    ] {
        assert!(unreadable(notebook, &bytes), "{bytes:02x?}");
    }
}

#[test]
fn a_note_payload_that_breaks_a_rule_is_unreadable() {
    let (note, _) = written_note();
    for bytes in [
        with_byte(NOTE_PAYLOAD, 33, 4),
        hex(&NOTE_PAYLOAD.replace(" 01 2b510000", " 01")),
    ] {
        assert!(unreadable(note, &bytes), "{bytes:02x?}");
    }
}

#[test]
fn a_block_payload_that_breaks_a_rule_is_unreadable() {
    let (block, _) = hello_block();
    for (at, byte) in [
        (17, 6),
        (18, 1),
        (18, 2),
        (19, 9),
        (22, 0),
        (50, 0),
        (38, 8),
        (23, 0),
    ] {
        assert!(
            unreadable(block, &with_byte(BLOCK_PAYLOAD, at, byte)),
            "byte {at} set to {byte}"
        );
    }
}

#[test]
fn a_payload_of_a_newer_format_is_told_apart() {
    let (block, _) = hello_block();
    let mut bytes = hex(BLOCK_PAYLOAD);
    bytes[0] = 3;
    assert_eq!(
        content_from_payload(block, &bytes),
        Err(PayloadProblem::NewerFormat(3))
    );
}

fn hello_block_of(kind: Kind) -> (ContentId, Content) {
    let (id, Content::Block(note_block)) = hello_block() else {
        unreachable!()
    };
    let mut parts = note_block.block.into_parts();
    parts.kind = kind;
    let block = Block::new(parts).expect("a block");
    (
        id,
        Content::Block(NoteBlock {
            note: note_block.note,
            block,
        }),
    )
}

#[test]
fn a_dash_is_written_in_format_2_and_a_block_of_every_other_kind_in_format_1() {
    let payload_of = |format: &str, kind: &str, checked: &str| {
        hex(&format!(
            "{format} 0190a4b26c0070008000000000000002 {kind} {checked} 00 0100 80 0b000000 \
             48656c6c6f20776f726c64 09000000 000000000500000001"
        ))
    };
    for (kind, bytes) in [
        (Kind::Body, payload_of("01", "00", "00")),
        (Kind::LargeHeading, payload_of("01", "01", "00")),
        (Kind::SmallHeading, payload_of("01", "02", "00")),
        (Kind::Bullet, payload_of("01", "03", "00")),
        (Kind::Numbered, payload_of("01", "04", "00")),
        (
            Kind::Checkbox { checked: false },
            payload_of("01", "05", "00"),
        ),
        (
            Kind::Checkbox { checked: true },
            payload_of("01", "05", "01"),
        ),
        (Kind::Dash, payload_of("02", "06", "00")),
    ] {
        let (id, block) = hello_block_of(kind);
        assert_eq!(payload(&block), bytes, "{kind:?}");
        assert_eq!(content_from_payload(id, &bytes), Ok(block), "{kind:?}");
    }
}

#[test]
fn format_2_holds_a_dash_and_nothing_else() {
    let (block, _) = hello_block();
    let (note, _) = written_note();
    let (notebook, _) = journal();
    assert!(unreadable(block, &with_byte(BLOCK_PAYLOAD, 0, 2)));
    assert!(unreadable(note, &with_byte(NOTE_PAYLOAD, 0, 2)));
    assert!(unreadable(notebook, &with_byte(JOURNAL_PAYLOAD, 0, 2)));
}

#[test]
fn a_checked_checkbox_list_item_sets_its_flag() {
    let (id, Content::Block(note_block)) = hello_block() else {
        unreachable!()
    };
    let mut parts = note_block.block.into_parts();
    parts.kind = Kind::Checkbox { checked: true };
    parts.indent = Indent::new(3).expect("an indent");
    let checked = Content::Block(NoteBlock {
        note: note_block.note,
        block: Block::new(parts).expect("a block"),
    });
    let bytes = payload(&checked);
    assert_eq!(&bytes[17..20], [5, 1, 3]);
    assert_eq!(content_from_payload(id, &bytes), Ok(checked));
}

fn some_id() -> impl Strategy<Value = Id> {
    any::<[u8; 16]>().prop_map(Id::from_bytes)
}

fn some_time() -> impl Strategy<Value = Time> {
    any::<i64>().prop_map(Time::from_unix_millis)
}

fn some_text() -> impl Strategy<Value = String> {
    "[a-zA-Z0-9 .,éß漢😀\u{200d}\t-]{0,24}"
}

fn some_kind() -> impl Strategy<Value = Kind> {
    prop_oneof![
        Just(Kind::Body),
        Just(Kind::LargeHeading),
        Just(Kind::SmallHeading),
        Just(Kind::Bullet),
        Just(Kind::Dash),
        Just(Kind::Numbered),
        any::<bool>().prop_map(|checked| Kind::Checkbox { checked }),
    ]
}

fn canonical_spans(text: &str, formats: &[u8]) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    for ((start, character), &bits) in text.char_indices().zip(formats.iter().cycle()) {
        let end = start + character.len_utf8();
        let span_formats = Formats::from_bits(bits % 32).expect("formats");
        if span_formats.is_none() {
            continue;
        }
        let offset = |byte| TextOffset::new(text, byte).expect("an offset");
        match spans.last_mut() {
            Some(last) if last.end.get() == start && last.formats == span_formats => {
                last.end = offset(end);
            }
            _ => spans.push(Span {
                start: offset(start),
                end: offset(end),
                formats: span_formats,
            }),
        }
    }
    spans
}

fn some_content() -> impl Strategy<Value = Content> {
    let notebook = (
        some_id(),
        "[a-zA-Zé漢0-9]([a-zA-Z é漢0-9]{0,20}[a-zA-Zé0-9])?",
        some_time(),
    )
        .prop_map(|(id, name, created)| {
            Content::Notebook(NotebookToPut {
                id: NotebookId::new(id),
                name,
                created,
            })
        });
    let note = (
        (some_id(), some_id(), some_time(), some_time()),
        proptest::option::of(any::<i32>()),
        proptest::option::of(some_time()),
    )
        .prop_map(|((id, notebook, created, modified), written, deleted)| {
            Content::Note(NoteToPut {
                id: NoteId::new(id),
                notebook: NotebookId::new(notebook),
                created,
                modified,
                written,
                deleted,
            })
        });
    let block = (
        (
            some_id(),
            some_id(),
            proptest::collection::vec(any::<u8>(), 1..12),
        ),
        (
            some_kind(),
            0..=8_u8,
            some_text(),
            proptest::collection::vec(any::<u8>(), 1..6),
        ),
    )
        .prop_map(|((id, note, mut key), (kind, indent, text, formats))| {
            if key.last() == Some(&0) {
                key.push(1);
            }
            let spans = canonical_spans(&text, &formats);
            Content::Block(NoteBlock {
                note: NoteId::new(note),
                block: Block::new(BlockParts {
                    id: BlockId::new(id),
                    order_key: OrderKey::from_bytes(key).expect("a key"),
                    kind,
                    indent: Indent::new(indent).expect("an indent"),
                    text,
                    spans,
                })
                .expect("a block"),
            })
        });
    prop_oneof![notebook, note, block]
}

const fn id_of(content: &Content) -> ContentId {
    match content {
        Content::Notebook(notebook) => ContentId::Notebook(notebook.id),
        Content::Note(note) => ContentId::Note(note.id),
        Content::Block(note_block) => ContentId::Block(note_block.block.id()),
    }
}

fn holds_a_line_break_an_older_build_kept(text: &[u8]) -> bool {
    text.iter().any(|byte| matches!(byte, 0x0b | 0x0c))
        || text.windows(2).any(|pair| pair == [0xc2, 0x85])
        || text
            .windows(3)
            .any(|three| three == [0xe2, 0x80, 0xa8] || three == [0xe2, 0x80, 0xa9])
}

fn block_text_bytes(payload: &[u8]) -> Option<&[u8]> {
    let key_length = usize::from(u16::from_le_bytes(payload.get(20..22)?.try_into().ok()?));
    let text_length_at = 22 + key_length;
    let text_length = u32::from_le_bytes(
        payload
            .get(text_length_at..text_length_at + 4)?
            .try_into()
            .ok()?,
    );
    let text_at = text_length_at + 4;
    payload.get(text_at..text_at + usize::try_from(text_length).ok()?)
}

proptest! {
    #[test]
    fn generated_content_comes_back_from_its_payload_and_gives_the_same_bytes_again(content in some_content()) {
        let bytes = payload(&content);
        let read = content_from_payload(id_of(&content), &bytes);
        prop_assert_eq!(read.as_ref(), Ok(&content));
        prop_assert_eq!(payload(&read.expect("read")), bytes);
    }

    #[test]
    fn generated_bytes_that_read_as_a_payload_are_that_payload_byte_for_byte(
        content in some_content(),
        at in any::<proptest::sample::Index>(),
        byte in any::<u8>(),
    ) {
        let mut bytes = payload(&content);
        let place = at.index(bytes.len());
        bytes[place] = byte;
        if let Ok(read) = content_from_payload(id_of(&content), &bytes) {
            let text_bytes = block_text_bytes(&bytes);
            let text_changed = match &read {
                Content::Block(note_block) => {
                    text_bytes != Some(note_block.block.text().as_bytes())
                }
                _ => false,
            };
            if text_changed {
                prop_assert!(text_bytes.is_some_and(holds_a_line_break_an_older_build_kept));
            } else {
                prop_assert_eq!(payload(&read), bytes);
            }
        }
    }
}
