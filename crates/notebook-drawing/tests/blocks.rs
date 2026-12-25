use notebook_model::{
    Block, BlockId, BlockParts, Formats, Id, Indent, Kind, OrderKey, Span, TextOffset, Time,
};

pub const SAMPLE: &str = "Notebook keeps every note in one continuous scroll, so a person can read a whole \
                          notebook from top to bottom without opening anything.";

pub fn block_with_spans(
    kind: Kind,
    indent: u8,
    text: &str,
    spans: &[(usize, usize, Formats)],
) -> Block {
    let offset = |byte| TextOffset::new(text, byte).expect("a character boundary");
    Block::new(BlockParts {
        id: BlockId::new(Id::new(
            Time::from_unix_millis(1_700_000_000_000),
            [indent; 10],
        )),
        order_key: OrderKey::between(None, None),
        kind,
        indent: Indent::new(indent).expect("an indent from 0 to 8"),
        text: text.to_owned(),
        spans: spans
            .iter()
            .map(|&(start, end, formats)| Span {
                start: offset(start),
                end: offset(end),
                formats,
            })
            .collect(),
        sources: Vec::new(),
        annotations: Vec::new(),
    })
    .expect("a valid block")
}

pub fn block(kind: Kind, indent: u8, text: &str) -> Block {
    block_with_spans(kind, indent, text, &[])
}
