use notebook_editing::Edit;
use notebook_editor::{format_toggled, formats_throughout};
use notebook_model::{
    Block, BlockId, BlockParts, Formats, Id, Indent, Kind, NoteBlock, NoteId, OrderKey, Span,
    TextOffset, TextPosition, TextSelection, Time,
};

fn id(number: u8) -> BlockId {
    BlockId::new(Id::new(
        Time::from_unix_millis(1_700_000_000_000),
        [number; 10],
    ))
}

fn block(number: u8, text: &str, bold: Option<(usize, usize)>) -> NoteBlock {
    let offset = |byte| TextOffset::new(text, byte).expect("a character boundary");
    NoteBlock {
        note: NoteId::new(Id::new(Time::from_unix_millis(1_700_000_000_000), [0; 10])),
        block: Block::new(BlockParts {
            id: id(number),
            order_key: OrderKey::from_bytes(vec![number.saturating_mul(16)]).expect("an order key"),
            kind: Kind::Body,
            indent: Indent::new(0).expect("an indent"),
            text: text.to_owned(),
            spans: bold
                .map(|(start, end)| Span {
                    start: offset(start),
                    end: offset(end),
                    formats: Formats::BOLD,
                })
                .into_iter()
                .collect(),
            sources: Vec::new(),
            annotations: Vec::new(),
        })
        .expect("a block"),
    }
}

fn position(block: u8, text: &str, byte: usize) -> TextPosition {
    TextPosition::new(
        id(block),
        TextOffset::new(text, byte).expect("a character boundary"),
    )
}

const fn bolding(anchor: TextPosition, head: TextPosition, on: bool) -> Edit {
    Edit::SetFormat {
        start: anchor,
        end: head,
        format: Formats::BOLD,
        on,
    }
}

#[test]
fn a_format_is_cleared_when_every_character_of_the_selection_has_it_and_set_otherwise() {
    let blocks = [
        block(1, "abcd", Some((1, 4))),
        block(2, "", None),
        block(3, "efgh", Some((0, 2))),
    ];
    let toggled =
        |anchor, head| format_toggled(&blocks, TextSelection { anchor, head }, Formats::BOLD);
    let (in_first, in_last) = (position(1, "abcd", 1), position(3, "efgh", 2));
    let past_bold = position(3, "efgh", 3);
    let before_bold = position(1, "abcd", 0);

    assert_eq!(
        toggled(in_first, in_last),
        Some(bolding(in_first, in_last, false))
    );
    assert_eq!(
        toggled(in_last, in_first),
        Some(bolding(in_last, in_first, false))
    );
    assert_eq!(
        toggled(in_first, past_bold),
        Some(bolding(in_first, past_bold, true))
    );
    assert_eq!(
        toggled(before_bold, in_last),
        Some(bolding(before_bold, in_last, true))
    );
}

#[test]
fn a_format_action_makes_no_edit_at_a_caret_or_over_a_selection_with_no_characters() {
    let blocks = [block(1, "ab", None), block(2, "cd", None)];
    let caret = position(1, "ab", 1);
    let between = TextSelection {
        anchor: position(1, "ab", 2),
        head: position(2, "cd", 0),
    };

    assert_eq!(
        format_toggled(&blocks, TextSelection::caret(caret), Formats::ITALIC),
        None
    );
    assert_eq!(format_toggled(&blocks, between, Formats::ITALIC), None);
}

#[test]
fn a_selection_has_the_formats_every_one_of_its_characters_has() {
    let blocks = [
        block(1, "abcd", Some((1, 4))),
        block(2, "", None),
        block(3, "efgh", Some((0, 2))),
    ];
    let throughout = |anchor, head| formats_throughout(&blocks, TextSelection { anchor, head });
    let (in_first, in_last) = (position(1, "abcd", 1), position(3, "efgh", 2));

    assert_eq!(throughout(in_first, in_last), Formats::BOLD);
    assert_eq!(throughout(in_last, in_first), Formats::BOLD);
    assert_eq!(throughout(in_first, position(3, "efgh", 3)), Formats::NONE);
    assert_eq!(throughout(in_first, in_first), Formats::NONE);
}
