use notebook_model::NoteId;

use crate::notebook_view::NotebookView;

impl NotebookView {
    /// The note at the reading line: the first whose blocks end below the reading line, or `None` when
    /// there is no note.
    ///
    /// The reading line is the top of the viewport. Where the notes at the end are too short for the last one to be
    /// read there, the line goes down the viewport over the last viewport height of scrolling, and reaches the
    /// bottom of the last note's blocks as the viewport reaches the end, so that it crosses every note on the way.
    #[must_use]
    pub fn note_at_reading_line(&self) -> Option<NoteId> {
        let reading_line = self.reading_line();
        let contents = &self.placed.note_contents;
        let read = contents.partition_point(|content| content.bottom() <= reading_line);
        contents
            .get(read)
            .or_else(|| contents.last())
            .map(|content| content.note)
    }

    fn reading_line(&self) -> u64 {
        let viewport_offset = self.viewport_offset();
        let last_offset = self.largest_viewport_offset();
        let [.., before_last, last] = self.placed.note_contents.as_slice() else {
            return viewport_offset;
        };
        if before_last.bottom() <= last_offset {
            return viewport_offset;
        }
        let descent_length = last_offset.min(u64::from(self.viewport_height()));
        let descent_start = last_offset - descent_length;
        let descent_end = last.bottom();
        let Some(scrolled_in_descent) = viewport_offset.checked_sub(descent_start) else {
            return viewport_offset;
        };
        ((descent_end - descent_start) * scrolled_in_descent)
            .checked_div(descent_length)
            .map_or(descent_end, |descended| descent_start + descended)
    }
}
