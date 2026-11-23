use host_contract::{HostRequest, HostTime};
use notebook_model::{BlockId, NoteId, NoteOrder};
use notebook_view::ViewportAnchor;

use super::NotebookApp;
use crate::block_layouts::LayingOut;

impl NotebookApp {
    pub(super) fn take_note_order_at_open(&mut self) {
        if let Some(choices) = self.library.choices_at_open() {
            self.model = self.model.clone().with_note_order(choices.note_order);
        }
    }

    /// Follows a note order the person chose: saves what is unsaved, so that the notes are placed by what is
    /// stored, and puts the notes in the new order with no read.
    pub(super) fn follow_note_order(&mut self, before: NoteOrder, time: HostTime) {
        let note_order = self.model.note_order();
        if note_order == before {
            return;
        }
        self.library.keep_note_order(note_order);
        self.save(time);
        self.requests.push(HostRequest::Frame);
    }

    /// Moves the notes whose saved dates no longer place them where they are, in the library, the notebook view and
    /// the note list at once, keeping the block under the caret where it is on screen when the viewport shows it, and
    /// the viewport anchor's block otherwise.
    pub(super) fn follow_moved_notes(&mut self) {
        let kept = self.block_kept_on_screen();
        let kept_anchor = kept.and_then(|block| self.view.as_ref()?.viewport_anchor_on(block));
        if !self.library.put_notes_in_order(kept) {
            return;
        }
        let Some(state) = self.host_state else {
            return;
        };
        let environment = self.text_layout_environment(state, self.model.text_size());
        self.lay_out_loaded_blocks(environment, LayingOut::OnlyBlocksLaidOut);
        let run = self.laid_out_run();
        let kept_anchor = kept_anchor.filter(|anchor| {
            run.blocks
                .iter()
                .any(|laid_out| laid_out.block == anchor.block)
        });
        let notes_in_order: Vec<NoteId> = self
            .library
            .notebook()
            .map(|notebook| notebook.notes.iter().map(|note| note.id).collect())
            .unwrap_or_default();
        if let Some(view) = self.view.as_mut() {
            view.reorder_notes(&notes_in_order, run, kept_anchor);
        }
        self.report_own_change(false);
        self.keep_note_list_in_place(self.last_event_time);
        self.requests.push(HostRequest::Frame);
    }

    fn block_kept_on_screen(&self) -> Option<BlockId> {
        let view = self.view.as_ref()?;
        let caret_block = self.model.selection().map(|selection| selection.head.block);
        let in_viewport = view.blocks_in_viewport();
        caret_block
            .filter(|block| in_viewport.iter().any(|placed| placed.block == *block))
            .or_else(|| view.viewport_anchor().map(|anchor: ViewportAnchor| anchor.block))
    }
}
