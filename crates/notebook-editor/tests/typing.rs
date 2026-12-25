use host_contract::{InputOffset, InputRange};
use notebook_editor::{InputText, TypedPiece, typed_pieces, typing_formats};
use notebook_model::{
    Block, BlockId, BlockParts, Formats, Id, Indent, Kind, OrderKey, Span, TextOffset,
    TextPosition, Time,
};

fn id(number: u8) -> BlockId {
    BlockId::new(Id::new(
        Time::from_unix_millis(1_700_000_000_000),
        [number; 10],
    ))
}

fn position(block: u8, text: &str, byte: usize) -> TextPosition {
    TextPosition::new(
        id(block),
        TextOffset::new(text, byte).expect("a character boundary"),
    )
}

fn text(piece: &str) -> TypedPiece {
    TypedPiece::Text(piece.to_owned())
}

#[test]
fn typed_text_breaks_into_text_and_line_breaks_whichever_way_a_line_ends() {
    assert_eq!(
        typed_pieces("one\ntwo\r\nthree\rfour"),
        [
            text("one"),
            TypedPiece::LineBreak,
            text("two"),
            TypedPiece::LineBreak,
            text("three"),
            TypedPiece::LineBreak,
            text("four"),
        ]
    );
    assert_eq!(typed_pieces("\n"), [TypedPiece::LineBreak]);
    assert_eq!(typed_pieces("a\u{1b}b\tc\u{8}"), [text("ab\tc")]);
    assert_eq!(typed_pieces("\u{7f}"), []);
}

#[test]
fn every_character_at_which_a_line_must_break_types_as_a_line_break() {
    assert_eq!(
        typed_pieces("a\u{b}b\u{c}c\u{85}d\u{2028}e\u{2029}f"),
        [
            text("a"),
            TypedPiece::LineBreak,
            text("b"),
            TypedPiece::LineBreak,
            text("c"),
            TypedPiece::LineBreak,
            text("d"),
            TypedPiece::LineBreak,
            text("e"),
            TypedPiece::LineBreak,
            text("f"),
        ]
    );
}

fn formatted(text: &str, spans: &[(usize, usize, Formats)]) -> Block {
    Block::new(BlockParts {
        id: id(1),
        order_key: OrderKey::between(None, None),
        kind: Kind::Body,
        indent: Indent::new(0).expect("an indent"),
        text: text.to_owned(),
        spans: spans
            .iter()
            .map(|&(start, end, formats)| Span {
                start: TextOffset::new(text, start).expect("a character boundary"),
                end: TextOffset::new(text, end).expect("a character boundary"),
                formats,
            })
            .collect(),
        sources: Vec::new(),
        annotations: Vec::new(),
    })
    .expect("a block")
}

#[test]
fn typing_takes_the_formats_before_the_caret_without_highlight() {
    let block = formatted(
        "ab cd ef",
        &[
            (0, 2, Formats::BOLD),
            (3, 5, Formats::HIGHLIGHT.with(Formats::ITALIC)),
        ],
    );
    let at = |byte| {
        typing_formats(
            &block,
            TextOffset::new("ab cd ef", byte).expect("a boundary"),
        )
    };

    assert_eq!(at(0), Formats::BOLD);
    assert_eq!(at(2), Formats::BOLD);
    assert_eq!(at(3), Formats::NONE);
    assert_eq!(at(5), Formats::ITALIC);
    assert_eq!(at(8), Formats::NONE);
}

#[test]
fn the_input_text_joins_blocks_with_a_line_break_and_maps_offsets_both_ways() {
    let input = InputText::new([(id(1), "ab"), (id(2), ""), (id(3), "café")]);

    assert_eq!(input.text(), "ab\n\ncafé");
    assert_eq!(input.end(), InputOffset(9));
    assert_eq!(
        input.input_offset(position(3, "café", 5)),
        Some(InputOffset(9))
    );
    assert_eq!(input.input_offset(position(9, "", 0)), None);
    assert_eq!(
        [0, 2, 3, 4, 7, 8, 40].map(|byte| input.text_position(InputOffset(byte))),
        [
            Some(position(1, "ab", 0)),
            Some(position(1, "ab", 2)),
            Some(position(2, "", 0)),
            Some(position(3, "café", 0)),
            Some(position(3, "café", 3)),
            Some(position(3, "café", 3)),
            Some(position(3, "café", 5)),
        ]
    );
    assert_eq!(
        input.block_range(id(2)),
        Some(InputRange {
            start: InputOffset(3),
            end: InputOffset(3)
        })
    );
}
