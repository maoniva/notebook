use notebook_model::NoteId;

use crate::notebook_view::NotebookView;

/// Where a note's text lies in the notebook view: from the top of its first block to the bottom of its last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteText {
    /// The note.
    pub note: NoteId,
    /// How far the top of its first block is from the top of the notebook view.
    pub top: u64,
    /// How far the bottom of its last block is from the top of the notebook view.
    pub bottom: u64,
}

impl NotebookView {
    /// Where the text of each note lies, its blocks without its margins and its note date, for the notes whose
    /// text overlaps the stretch from `top` to `bottom` of the notebook view, in notebook order. A note whose blocks
    /// are not all laid out is given by its estimated note height less its note date.
    #[must_use]
    pub fn note_texts_overlapping(&self, top: u64, bottom: u64) -> Vec<NoteText> {
        let contents = &self.placed.note_contents;
        let first = contents.partition_point(|content| content.bottom() <= top);
        contents[first..]
            .iter()
            .take_while(|content| content.top < bottom)
            .map(|content| NoteText {
                note: content.note,
                top: content.top,
                bottom: content.bottom(),
            })
            .filter(|text| text.bottom > top)
            .collect()
    }
}
