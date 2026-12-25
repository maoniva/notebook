use notebook_model::NoteId;

use crate::notebook_view::NotebookView;
use crate::placing::NoteContent;
use crate::view_places::Anchoring;

impl NotebookView {
    /// Gives every note `note_date_height` pixels above its first block for its note date and the space below it, or
    /// 0 when no note date shows. The height is part of each note height, exact or estimated, so the notes' heights
    /// are to hold it already. The viewport anchor keeps its block where it was on screen.
    pub fn set_note_date_height(&mut self, note_date_height: u32) {
        self.note_date_height = note_date_height;
        self.place_again(Anchoring::KeepWhatIsOnScreen);
    }

    /// The pixels every note has above its first block for its note date and the space below it, or 0 when no note date
    /// shows.
    #[must_use]
    pub const fn note_date_height(&self) -> u32 {
        self.note_date_height
    }

    /// The notes whose note date, or the space below it, the viewport shows some of, in notebook order, each with how
    /// far the note date's top is from the top of the notebook view. None when no note date shows.
    #[must_use]
    pub fn note_dates_in_viewport(&self) -> Vec<(NoteId, u64)> {
        let contents = self.contents_below_note_dates();
        let first = contents.partition_point(|content| content.top <= self.viewport_offset());
        contents[first..]
            .iter()
            .map(|content| (content.note, content.note_date_top()))
            .take_while(|(_, top)| *top < self.viewport_bottom())
            .collect()
    }

    pub(crate) fn contents_below_note_dates(&self) -> &[NoteContent] {
        if self.note_date_height == 0 {
            &[]
        } else {
            &self.placed.note_contents
        }
    }
}
