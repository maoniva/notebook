use notebook_editing::LoadedRun;
use notebook_model::{
    Block, BlockId, BlockParts, Formats, Id, Indent, Kind, NoteBlock, NoteId, OrderKey, Span,
    TextOffset, TextPosition, TextSelection, Time,
};

pub const BODY: Kind = Kind::Body;
pub const UNCHECKED: Kind = Kind::Checkbox { checked: false };
pub const CHECKED: Kind = Kind::Checkbox { checked: true };
pub const BOLD: Formats = Formats::BOLD;
pub const ITALIC: Formats = Formats::ITALIC;

pub fn note(number: u8) -> NoteId {
    NoteId::new(Id::new(
        Time::from_unix_millis(1_700_000_000_000),
        [number; 10],
    ))
}

pub fn id(number: u8) -> BlockId {
    BlockId::new(Id::new(
        Time::from_unix_millis(1_700_000_000_001),
        [number; 10],
    ))
}

pub fn key(byte: u8) -> OrderKey {
    OrderKey::from_bytes(vec![byte]).expect("a byte other than 0 is an order key")
}

pub fn indent(depth: u8) -> Indent {
    Indent::new(depth).expect("an indent from 0 to 8")
}

pub fn text_offset(text: &str, byte: usize) -> TextOffset {
    TextOffset::new(text, byte).expect("a character boundary")
}

pub fn span(start: usize, end: usize, formats: Formats) -> Span {
    let text = "x".repeat(end);
    Span {
        start: text_offset(&text, start),
        end: text_offset(&text, end),
        formats,
    }
}

pub struct Written {
    pub note: u8,
    pub id: u8,
    pub key: u8,
    pub kind: Kind,
    pub indent: u8,
    pub text: &'static str,
    pub spans: Vec<Span>,
}

pub const fn written((note, id, key): (u8, u8, u8), kind: Kind, text: &'static str) -> Written {
    Written {
        note,
        id,
        key,
        kind,
        indent: 0,
        text,
        spans: Vec::new(),
    }
}

impl Written {
    pub fn indented(self, depth: u8) -> Self {
        Self {
            indent: depth,
            ..self
        }
    }

    pub fn with_spans(self, spans: Vec<Span>) -> Self {
        Self { spans, ..self }
    }

    pub fn note_block(&self) -> NoteBlock {
        NoteBlock {
            note: note(self.note),
            block: Block::new(BlockParts {
                id: id(self.id),
                order_key: key(self.key),
                kind: self.kind,
                indent: indent(self.indent),
                text: self.text.to_owned(),
                spans: self.spans.clone(),
                sources: Vec::new(),
                annotations: Vec::new(),
            })
            .expect("a block in canonical form"),
        }
    }
}

pub fn blocks(written: &[Written]) -> Vec<NoteBlock> {
    written.iter().map(Written::note_block).collect()
}

pub const fn whole_run(blocks: &[NoteBlock]) -> LoadedRun<'_> {
    LoadedRun {
        blocks,
        reaches_start: true,
        reaches_end: true,
    }
}

pub fn at(block: u8, text: &str, byte: usize) -> TextPosition {
    TextPosition::new(id(block), text_offset(text, byte))
}

pub fn caret(block: u8, text: &str, byte: usize) -> TextSelection {
    TextSelection::caret(at(block, text, byte))
}

pub fn texts(put: &[NoteBlock]) -> Vec<(BlockId, &str)> {
    put.iter()
        .map(|note_block| (note_block.block.id(), note_block.block.text()))
        .collect()
}
