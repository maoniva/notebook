use notebook_model::{
    BlockError, Formats, Fragment, FragmentBlock, FragmentError, Indent, Kind, Span, TextOffset,
};

fn indent(depth: u8) -> Indent {
    Indent::new(depth).expect("an indent from 0 to 8")
}

fn span(text: &str, start: usize, end: usize, formats: Formats) -> Span {
    Span {
        start: TextOffset::new(text, start).expect("a character boundary"),
        end: TextOffset::new(text, end).expect("a character boundary"),
        formats,
    }
}

#[test]
fn a_fragment_block_keeps_its_kind_indent_text_and_spans() {
    let text = "Milk and bread";
    let block = FragmentBlock::new(
        Kind::Checkbox { checked: true },
        indent(2),
        text.to_owned(),
        vec![span(text, 0, 4, Formats::BOLD)],
    )
    .expect("a fragment block in canonical form");

    assert_eq!(block.kind(), Kind::Checkbox { checked: true });
    assert_eq!(block.indent(), indent(2));
    assert_eq!(block.text(), "Milk and bread");
    assert_eq!(block.spans(), [span(text, 0, 4, Formats::BOLD)]);
}

#[test]
fn a_fragment_block_holds_no_line_break_and_its_spans_are_canonical() {
    let built =
        |text: &str, spans| FragmentBlock::new(Kind::Body, indent(0), text.to_owned(), spans);
    let text = "ab";

    for text in [
        "a\nb",
        "a\rb",
        "a\r\nb",
        "a\u{b}b",
        "a\u{c}b",
        "a\u{85}b",
        "a\u{2028}b",
        "a\u{2029}b",
    ] {
        assert_eq!(
            built(text, Vec::new()),
            Err(BlockError::TextHoldsLineBreak),
            "{text:?}"
        );
    }
    assert_eq!(built("a\0b", Vec::new()), Err(BlockError::TextHoldsNul));
    assert_eq!(
        built(
            text,
            vec![
                span(text, 0, 1, Formats::BOLD),
                span(text, 1, 2, Formats::BOLD)
            ]
        ),
        Err(BlockError::SpansNotJoined)
    );
    assert_eq!(
        built(text, vec![span(text, 0, 1, Formats::NONE)]),
        Err(BlockError::SpanHasNoFormats)
    );
}

#[test]
fn a_fragment_holds_at_least_one_block() {
    let empty_body = FragmentBlock::new(Kind::Body, indent(0), String::new(), Vec::new())
        .expect("an empty block");

    assert_eq!(Fragment::new(Vec::new()), Err(FragmentError::NoBlocks));
    assert_eq!(
        Fragment::new(vec![empty_body.clone()]).map(|fragment| fragment.blocks().to_vec()),
        Ok(vec![empty_body])
    );
}
