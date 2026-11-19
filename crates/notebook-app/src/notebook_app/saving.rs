use std::time::Duration;

use host_contract::{HostRequest, HostTime};
use notebook_library::ViewToSave;
use notebook_model::Time;
use notebook_store::{NoteHeight, NoteSummary, ViewportAnchorToSave};
use notebook_view::{NotebookView, ViewportAnchor};

use super::NotebookApp;
use crate::environment::text_layout_environment;

impl NotebookApp {
    /// The notes of the open notebook, in notebook order as edits leave them, or none until the read at launch is
    /// taken in.
    ///
    /// A host sees no note's summary, so this is how a script sees which notes an edit removed and when a note was
    /// last modified.
    #[must_use]
    pub fn notes(&self) -> &[NoteSummary] {
        self.library
            .notebook()
            .map_or(&[], |notebook| notebook.notes.as_slice())
    }

    /// The viewport anchor, or `None` until the notebook view is open with a block laid out.
    ///
    /// A host sees the frames but not which block the viewport keeps still, so this is how a script sees the
    /// viewport anchor a save carries.
    #[must_use]
    pub fn viewport_anchor(&self) -> Option<ViewportAnchor> {
        self.view.as_ref().and_then(NotebookView::viewport_anchor)
    }

    pub(super) fn wall_time(&self, time: HostTime) -> Time {
        let since_launch = i64::try_from(time.0.as_millis()).unwrap_or(i64::MAX);
        Time::from_unix_millis(self.launch_time.unix_millis().saturating_add(since_launch))
    }

    pub(super) fn ask_for_the_save_wake(&mut self) {
        let launch = self.launch_time.unix_millis();
        self.wakes.save = self.library.save_due().map(|due| {
            let since_launch = u64::try_from(due.unix_millis().saturating_sub(launch)).unwrap_or(0);
            HostTime(Duration::from_millis(since_launch))
        });
    }

    pub(super) fn save_if_due(&mut self, time: HostTime) {
        if self.wakes.save_is_due(time) {
            self.save(time);
        }
    }

    pub(super) fn save(&mut self, time: HostTime) {
        let view = self.view_to_save();
        self.library.save(view, self.wall_time(time));
        self.ask_for_the_save_wake();
    }

    pub(super) fn save_on_leaving(&mut self, time: HostTime) {
        self.end_composition_for_own_change();
        self.save(time);
    }

    pub(super) fn save_and_close(&mut self, time: HostTime) {
        self.end_composition_for_own_change();
        self.save(time);
        self.requests.push(HostRequest::Close);
    }

    fn view_to_save(&self) -> Option<ViewToSave> {
        let state = self.host_state?;
        let view = self.view.as_ref()?;
        let environment = self.storage_environment(text_layout_environment(state, self.text_size));
        let note_heights = view
            .notes()
            .iter()
            .filter_map(|note| {
                Some(NoteHeight {
                    note: note.id,
                    height: note.exact_height?,
                })
            })
            .collect();
        let viewport_anchor = self.viewport_anchor_to_save(view);
        Some(ViewToSave {
            environment,
            note_heights,
            viewport_anchor,
        })
    }

    fn viewport_anchor_to_save(&self, view: &NotebookView) -> Option<ViewportAnchorToSave> {
        let anchor = view.viewport_anchor()?;
        let notebook = self.library.notebook()?.id;
        let distance = anchor
            .distance_below_viewport_top
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        Some(ViewportAnchorToSave {
            notebook,
            block: anchor.block,
            distance_below_viewport_top: i32::try_from(distance).unwrap_or_default(),
            height_above_in_note: self.height_above_in_note(view, anchor),
        })
    }

    fn height_above_in_note(&self, view: &NotebookView, anchor: ViewportAnchor) -> Option<u32> {
        let loaded = self.library.loaded_blocks();
        let place = loaded
            .iter()
            .position(|note_block| note_block.block.id() == anchor.block)?;
        let note = loaded[place].note;
        let first_in_note = loaded[..place]
            .iter()
            .rposition(|note_block| note_block.note != note)
            .map_or(0, |before| before + 1);
        if first_in_note == 0 && !self.library.reaches_start() {
            return None;
        }
        let top_of = |block| {
            view.laid_out_blocks()
                .iter()
                .find(|placed| placed.block == block)
                .map(|placed| placed.block_top)
        };
        let note_top = top_of(loaded[first_in_note].block.id())?;
        let anchor_top = top_of(anchor.block)?;
        u32::try_from(anchor_top.checked_sub(note_top)?).ok()
    }
}
