use notebook_model::NoteId;

use crate::notebook_view::{LaidOutRun, NotebookView};
use crate::view_places::{Anchoring, ViewportAnchor};

impl NotebookView {
    /// Puts the notes in the order of `notes_in_order`, which names every note the view holds, and replaces the laid
    /// out blocks with `run`, which is one run in that order. `kept`'s block, which `run` holds, keeps its place on
    /// screen as far as the notebook view's ends allow; with none kept, the viewport offset stays. Every note keeps
    /// its height, so the notebook height does not change.
    pub fn reorder_notes(
        &mut self,
        notes_in_order: &[NoteId],
        run: LaidOutRun,
        kept: Option<ViewportAnchor>,
    ) {
        self.notes.sort_by_key(|entry| {
            notes_in_order
                .iter()
                .position(|note| *note == entry.id)
                .unwrap_or(usize::MAX)
        });
        self.remember_places_left_behind(&run);
        self.run_place = self.run_place_kept(&run);
        self.run = run;
        let anchoring = match kept {
            Some(kept) => {
                self.anchor = Some(kept);
                Anchoring::MoveToAnchor
            }
            None => Anchoring::KeepViewportOffset,
        };
        self.place_again(anchoring);
        self.notes_changed_since_run.clear();
    }
}
