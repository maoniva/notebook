//! The blocks of the large generated library's first twelve notes, in order, as `generate-library large` made them.

/// One block of a note: its kind as the library stores it, its indent, and its text.
pub struct NoteBlock {
    pub kind: u8,
    pub indent: u8,
    pub checked: bool,
    pub text: &'static str,
}

pub const PARAGRAPH: u8 = 0;
pub const LARGE_HEADING: u8 = 1;
pub const SMALL_HEADING: u8 = 2;
pub const BULLET: u8 = 3;
pub const NUMBERED: u8 = 4;
pub const CHECKBOX: u8 = 5;

pub fn note_blocks() -> Vec<NoteBlock> {
    include_str!("note-blocks.tsv")
        .lines()
        .filter_map(|line| {
            let mut fields = line.splitn(4, '\t');
            let kind = fields.next()?.parse().ok()?;
            let indent = fields.next()?.parse().ok()?;
            let checked = fields.next()? == "1";
            let text = fields.next()?;
            (!text.is_empty()).then_some(NoteBlock { kind, indent, checked, text })
        })
        .collect()
}
