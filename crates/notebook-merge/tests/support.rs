use notebook_model::{
    Block, BlockId, BlockParts, Formats, Id, Indent, Kind, NoteBlock, NoteId, OrderKey, Span,
    TextOffset,
};

pub const fn id(last: u8) -> Id {
    let mut bytes = [0; 16];
    bytes[15] = last;
    Id::from_bytes(bytes)
}

pub const fn note_id(last: u8) -> NoteId {
    NoteId::new(id(last))
}

pub const fn block_id(last: u8) -> BlockId {
    BlockId::new(id(last))
}

pub fn key(bytes: &[u8]) -> OrderKey {
    OrderKey::from_bytes(bytes.to_vec()).expect("an order key")
}

pub struct Sketch {
    pub note: u8,
    pub text: &'static str,
    pub kind: Kind,
    pub indent: u8,
    pub order_key: &'static [u8],
    pub spans: Vec<(usize, usize, Formats)>,
}

pub const fn sketch(text: &'static str) -> Sketch {
    Sketch {
        note: 1,
        text,
        kind: Kind::Body,
        indent: 0,
        order_key: &[0x80],
        spans: Vec::new(),
    }
}

impl Sketch {
    pub fn formatted(mut self, start: usize, end: usize, formats: Formats) -> Self {
        self.spans.push((start, end, formats));
        self
    }

    pub const fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    pub const fn indent(mut self, indent: u8) -> Self {
        self.indent = indent;
        self
    }

    pub const fn in_note(mut self, note: u8) -> Self {
        self.note = note;
        self
    }

    pub const fn at(mut self, order_key: &'static [u8]) -> Self {
        self.order_key = order_key;
        self
    }

    pub fn block(self) -> NoteBlock {
        self.block_with_id(block_id(1))
    }

    pub fn block_with_id(&self, id: BlockId) -> NoteBlock {
        let spans = self
            .spans
            .iter()
            .map(|&(start, end, formats)| Span {
                start: TextOffset::new(self.text, start).expect("a start"),
                end: TextOffset::new(self.text, end).expect("an end"),
                formats,
            })
            .collect();
        let block = Block::new(BlockParts {
            id,
            order_key: key(self.order_key),
            kind: self.kind,
            indent: Indent::new(self.indent).expect("an indent"),
            text: self.text.to_owned(),
            spans,
        })
        .expect("a block");
        NoteBlock {
            note: note_id(self.note),
            block,
        }
    }
}
