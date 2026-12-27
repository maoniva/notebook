use notebook_model::NoteId;

use crate::notebook_view::NotebookView;

/// Where a note's content lies in the notebook view: from the top of its note date when one shows, else of its first
/// block, to the bottom of its last block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteContentPlace {
    /// The note.
    pub note: NoteId,
    /// How far the top of its note date, or of its first block when no date shows, is from the top of the notebook
    /// view.
    pub top: u64,
    /// How far the bottom of its last block is from the top of the notebook view.
    pub bottom: u64,
}

impl NotebookView {
    /// Where the content of each note lies, its note date and its blocks without its margins, for the notes whose
    /// content overlaps the stretch from `top` to `bottom` of the notebook view, in notebook order. A note whose
    /// blocks are not all laid out is given by its estimated note height.
    #[must_use]
    pub fn note_contents_overlapping(&self, top: u64, bottom: u64) -> Vec<NoteContentPlace> {
        let contents = &self.placed.note_contents;
        let first = contents.partition_point(|content| content.bottom() <= top);
        contents[first..]
            .iter()
            .take_while(|content| content.note_date_top() < bottom)
            .map(|content| NoteContentPlace {
                note: content.note,
                top: content.note_date_top(),
                bottom: content.bottom(),
            })
            .collect()
    }
}
