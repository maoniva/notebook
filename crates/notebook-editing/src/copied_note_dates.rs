use notebook_model::{Formats, Fragment, FragmentBlock, Indent, Kind, NoteBlock, NoteId};

use crate::markdown_text::markdown_text;
use crate::plain_text::fragment_of_lines_in_formats;

/// A note date a selection holds, as a copy writes it for other apps: the note it is above, and its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopiedNoteDate {
    /// The note.
    pub note: NoteId,
    /// The words the note date shows.
    pub words: String,
}

impl CopiedNoteDate {
    /// The words written as Markdown, with a `\\` before each character Markdown would read as a mark.
    #[must_use]
    pub fn markdown(&self) -> String {
        fragment_of_lines_in_formats(&self.words, Formats::NONE).map_or_else(
            String::new,
            |fragment| {
                let paragraphs: Vec<String> = fragment.blocks().iter().map(markdown_text).collect();
                paragraphs.join("\n\n")
            },
        )
    }

    /// The fragment of a selection that holds a note date alone: one empty block, since a fragment does not carry a
    /// note date.
    ///
    /// # Panics
    ///
    /// Never: an empty block with no spans is a fragment.
    #[must_use]
    pub fn fragment_of_a_note_date_alone() -> Fragment {
        let indent = Indent::new(0).expect("0 is an indent");
        let empty = FragmentBlock::new(Kind::Body, indent, String::new(), Vec::new())
            .expect("an empty text with no spans is a block's");
        Fragment::new(vec![empty]).expect("one block is a fragment")
    }
}

pub fn lines_under_note_dates(
    lines: Vec<String>,
    blocks: &[NoteBlock],
    note_dates: &[CopiedNoteDate],
) -> Vec<String> {
    let mut note_above = None;
    let mut written = Vec::with_capacity(lines.len() + note_dates.len());
    for (line, note_block) in lines.into_iter().zip(blocks) {
        if note_above.replace(note_block.note) != Some(note_block.note) {
            let of_note = note_dates
                .iter()
                .filter(|date| date.note == note_block.note);
            written.extend(of_note.map(|date| date.words.clone()));
        }
        written.push(line);
    }
    written
}
