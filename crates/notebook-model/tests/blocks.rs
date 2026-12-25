use notebook_model::{
    Block, BlockError, BlockId, BlockParts, Formats, Id, Indent, IndentError, Kind, OrderKey, Span,
    TextOffset, TextOffsetError, Time,
};

fn parts(text: &str, spans: Vec<Span>) -> BlockParts {
    BlockParts {
        id: BlockId::new(Id::new(Time::from_unix_millis(1_700_000_000_000), [7; 10])),
        order_key: OrderKey::between(None, None),
        kind: Kind::Body,
        indent: Indent::new(0).expect("0 is an indent"),
        text: text.to_owned(),
        spans,
        sources: Vec::new(),
        annotations: Vec::new(),
    }
}

fn text_offset(text: &str, byte: usize) -> TextOffset {
    TextOffset::new(text, byte).expect("a character boundary")
}

fn span(text: &str, start: usize, end: usize, formats: Formats) -> Span {
    Span {
        start: text_offset(text, start),
        end: text_offset(text, end),
        formats,
    }
}

#[test]
fn an_indent_is_built_from_0_to_8_and_no_further() {
    assert_eq!(Indent::new(0).map(Indent::get), Ok(0));
    assert_eq!(Indent::new(8).map(Indent::get), Ok(8));
    assert_eq!(Indent::new(9), Err(IndentError::OutOfRange(9)));
    assert_eq!(Indent::new(255), Err(IndentError::OutOfRange(255)));
}

#[test]
fn a_text_offset_is_built_only_on_a_character_boundary() {
    let text = "café!";
    assert_eq!(TextOffset::new(text, 3).map(TextOffset::get), Ok(3));
    assert_eq!(TextOffset::new(text, 5).map(TextOffset::get), Ok(5));
    assert_eq!(TextOffset::new(text, 6).map(TextOffset::get), Ok(6));
    assert_eq!(TextOffset::new(text, 0).map(TextOffset::get), Ok(0));
    assert_eq!(
        TextOffset::new(text, 4),
        Err(TextOffsetError::NotOnCharacterBoundary(4))
    );
    assert_eq!(
        TextOffset::new(text, 7),
        Err(TextOffsetError::PastTheEnd(7))
    );
}

#[test]
fn a_block_keeps_its_text_and_spans() {
    let text = "Hello world";
    let spans = vec![
        span(text, 0, 5, Formats::BOLD),
        span(text, 6, 9, Formats::BOLD.with(Formats::ITALIC)),
    ];
    let block = Block::new(parts(text, spans.clone())).expect("a valid block");
    assert_eq!(block.text(), "Hello world");
    assert_eq!(block.spans(), spans);
    assert_eq!(block.kind(), Kind::Body);
    assert_eq!(block.indent().get(), 0);
}

#[test]
fn a_block_text_cannot_hold_a_nul_character() {
    assert_eq!(
        Block::new(parts("a\0b", vec![])),
        Err(BlockError::TextHoldsNul)
    );
}

#[test]
fn a_block_text_cannot_hold_a_line_break() {
    for text in ["one\ntwo", "one\rtwo", "one\r\ntwo", "\n"] {
        assert_eq!(
            Block::new(parts(text, vec![])),
            Err(BlockError::TextHoldsLineBreak),
            "{text:?}"
        );
    }
    assert_eq!(
        Block::new(parts("one\ttwo", vec![])).map(|block| block.text().to_owned()),
        Ok("one\ttwo".to_owned())
    );
}

#[test]
fn formats_without_others_drop_only_those() {
    let bold_highlight = Formats::BOLD.with(Formats::HIGHLIGHT);
    assert_eq!(bold_highlight.without(Formats::HIGHLIGHT), Formats::BOLD);
    assert_eq!(Formats::BOLD.without(Formats::ITALIC), Formats::BOLD);
    assert_eq!(Formats::NONE.without(Formats::BOLD), Formats::NONE);
}

#[test]
fn spans_must_be_in_order_and_apart() {
    let text = "Hello world";
    let overlapping = vec![
        span(text, 0, 5, Formats::BOLD),
        span(text, 4, 9, Formats::ITALIC),
    ];
    assert_eq!(
        Block::new(parts(text, overlapping)),
        Err(BlockError::SpansOutOfOrder)
    );
    let reversed = vec![
        span(text, 6, 9, Formats::BOLD),
        span(text, 0, 5, Formats::ITALIC),
    ];
    assert_eq!(
        Block::new(parts(text, reversed)),
        Err(BlockError::SpansOutOfOrder)
    );
}

#[test]
fn a_span_must_hold_text_and_formats() {
    let text = "Hello world";
    assert_eq!(
        Block::new(parts(text, vec![span(text, 3, 3, Formats::BOLD)])),
        Err(BlockError::SpanIsEmpty)
    );
    assert_eq!(
        Block::new(parts(text, vec![span(text, 0, 3, Formats::NONE)])),
        Err(BlockError::SpanHasNoFormats)
    );
}

#[test]
fn touching_spans_with_the_same_formats_must_be_one() {
    let text = "Hello world";
    let touching = vec![
        span(text, 0, 3, Formats::BOLD),
        span(text, 3, 5, Formats::BOLD),
    ];
    assert_eq!(
        Block::new(parts(text, touching)),
        Err(BlockError::SpansNotJoined)
    );
    let different = vec![
        span(text, 0, 3, Formats::BOLD),
        span(text, 3, 5, Formats::ITALIC),
    ];
    assert_eq!(
        Block::new(parts(text, different)).map(|block| block.spans().len()),
        Ok(2)
    );
}

#[test]
fn a_span_must_lie_on_character_boundaries_of_its_own_text() {
    let other_text = "abcdef";
    let text = "café";
    assert_eq!(
        Block::new(parts(text, vec![span(other_text, 0, 4, Formats::BOLD)])),
        Err(BlockError::SpanOffTheText)
    );
    assert_eq!(
        Block::new(parts("ab", vec![span(other_text, 0, 4, Formats::BOLD)])),
        Err(BlockError::SpanOffTheText)
    );
}

#[test]
fn a_checkbox_list_item_keeps_whether_it_is_checked() {
    let mut checkbox = parts("Buy milk", vec![]);
    checkbox.kind = Kind::Checkbox { checked: true };
    assert_eq!(
        Block::new(checkbox).map(|block| block.kind()),
        Ok(Kind::Checkbox { checked: true })
    );
}

#[test]
fn formats_combine_and_report_what_they_hold() {
    let formats = Formats::BOLD.with(Formats::HIGHLIGHT);
    assert!(formats.contains(Formats::BOLD));
    assert!(!formats.contains(Formats::ITALIC));
    assert_eq!(formats.bits(), 17);
    assert_eq!(Formats::from_bits(17), Some(formats));
    assert_eq!(Formats::from_bits(32), None);
    assert_eq!(
        [
            Formats::BOLD,
            Formats::ITALIC,
            Formats::UNDERLINE,
            Formats::STRIKETHROUGH,
            Formats::HIGHLIGHT
        ]
        .map(Formats::bits),
        [1, 2, 4, 8, 16]
    );
}

#[test]
fn a_body_block_whose_whole_text_is_one_of_the_four_marks_is_a_section_break() {
    let section_break = |kind, text: &str| {
        Block::new(BlockParts {
            kind,
            ..parts(text, Vec::new())
        })
        .expect("a valid block")
        .is_section_break()
    };
    let marks = ["***", "...", "•••", "…"].map(|text| section_break(Kind::Body, text));
    assert_eq!(marks, [true; 4]);
    let others =
        ["**", "****", " ***", "*** ", "..", "·", ""].map(|text| section_break(Kind::Body, text));
    assert_eq!(others, [false; 7]);
    let other_kinds = [Kind::LargeHeading, Kind::Bullet, Kind::Dash, Kind::Numbered]
        .map(|kind| section_break(kind, "***"));
    assert_eq!(other_kinds, [false; 4]);
}

#[test]
fn a_kind_has_one_pair_of_stored_numbers_and_refuses_any_other() {
    let pairs = [
        ((0, 0), Kind::Body),
        ((1, 0), Kind::LargeHeading),
        ((2, 0), Kind::SmallHeading),
        ((3, 0), Kind::Bullet),
        ((4, 0), Kind::Numbered),
        ((5, 0), Kind::Checkbox { checked: false }),
        ((5, 1), Kind::Checkbox { checked: true }),
        ((6, 0), Kind::Dash),
    ];
    for ((kind, checked), expected) in pairs {
        assert_eq!(Kind::from_stored_numbers(kind, checked), Some(expected));
        assert_eq!(expected.stored_numbers(), (kind, checked));
    }
    for (kind, checked) in [(7, 0), (0, 1), (5, 2), (6, 1)] {
        assert_eq!(Kind::from_stored_numbers(kind, checked), None);
    }
}

#[test]
fn a_text_problem_names_what_a_block_text_cannot_hold() {
    assert_eq!(Block::text_problem("one two"), None);
    assert_eq!(Block::text_problem(""), None);
    assert_eq!(Block::text_problem("one\ttwo"), None);
    assert_eq!(Block::text_problem("a\0b"), Some(BlockError::TextHoldsNul));
    assert_eq!(
        Block::text_problem("one\ntwo"),
        Some(BlockError::TextHoldsLineBreak)
    );
    assert_eq!(
        Block::text_problem("one\rtwo"),
        Some(BlockError::TextHoldsLineBreak)
    );
}

#[test]
fn a_block_text_cannot_hold_any_character_at_which_a_line_must_break() {
    for text in [
        "one\u{b}two",
        "one\u{c}two",
        "one\u{85}two",
        "one\u{2028}two",
        "one\u{2029}two",
    ] {
        assert_eq!(
            Block::new(parts(text, vec![])),
            Err(BlockError::TextHoldsLineBreak),
            "{text:?}"
        );
    }
}

#[test]
fn a_block_under_a_new_order_key_keeps_everything_else() {
    let text = "Hello world";
    let mut first = parts(text, vec![span(text, 0, 5, Formats::BOLD)]);
    first.kind = Kind::Checkbox { checked: true };
    first.indent = Indent::new(3).expect("3 is an indent");
    let block = Block::new(first).expect("a valid block");
    let new_key = OrderKey::from_bytes(vec![0x42]).expect("an order key");

    let moved = block.clone().with_order_key(new_key);

    assert_eq!(moved.order_key().as_bytes(), [0x42]);
    assert_eq!(moved.id(), block.id());
    assert_eq!(moved.kind(), Kind::Checkbox { checked: true });
    assert_eq!(moved.indent().get(), 3);
    assert_eq!(moved.text(), "Hello world");
    assert_eq!(moved.spans(), [span(text, 0, 5, Formats::BOLD)]);
}

#[test]
fn a_line_break_an_older_build_kept_in_a_block_text_reads_as_a_space_and_the_spans_move_with_it() {
    let text = "one\u{2028}two";
    let kept = parts(
        text,
        vec![
            span(text, 0, 6, Formats::ITALIC),
            span(text, 6, 9, Formats::BOLD),
        ],
    );
    let read = Block::new(kept.with_older_line_breaks_as_spaces()).expect("a valid block");
    assert_eq!(read.text(), "one two");
    let spaced = "one two";
    assert_eq!(
        read.spans(),
        [
            span(spaced, 0, 4, Formats::ITALIC),
            span(spaced, 4, 7, Formats::BOLD),
        ]
    );
    for text in ["a\u{b}b", "a\u{c}b", "a\u{85}b", "a\u{2028}b", "a\u{2029}b"] {
        assert_eq!(
            parts(text, vec![]).with_older_line_breaks_as_spaces().text,
            "a b",
            "{text:?}"
        );
    }
    assert_eq!(
        parts("a\nb\rc", vec![])
            .with_older_line_breaks_as_spaces()
            .text,
        "a\nb\rc"
    );
}
