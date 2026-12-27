use geometry::WHOLE_SHARE;
use notebook_model::NoteId;

use crate::notebook_view::NotebookView;
use crate::view_places::Anchoring;

impl NotebookView {
    /// Holds margins: from then on, each note that [`Self::change_note`] changes keeps the margins it had before its
    /// first change. Margins that [`Self::keep_share_of_held_margins`] was giving up are held as they are now.
    pub fn hold_margins(&mut self) {
        if self.share_of_held_margins_kept < WHOLE_SHARE {
            self.held_margins = self
                .held_margins
                .iter()
                .filter_map(|held| self.placing().margins_now(held.note))
                .collect();
            self.share_of_held_margins_kept = WHOLE_SHARE;
        }
        self.margins_held = true;
    }

    /// Holds no margins from then on, and gives up those held but for `share` of them, in ten-thousandths: each note
    /// view's margins are that share of the way from those that follow its size to those it held. At a share of 0
    /// every held margin is given up. The note view being read keeps its top where it was on screen.
    pub fn keep_share_of_held_margins(&mut self, share: u32) {
        self.margins_held = false;
        self.share_of_held_margins_kept = share.min(WHOLE_SHARE);
        if self.held_margins.is_empty() {
            return;
        }
        if share == 0 {
            self.held_margins.clear();
        }
        self.place_again(Anchoring::KeepEditedNoteView);
    }

    /// Whether any note view still has some of the margins it held.
    #[must_use]
    pub const fn has_held_margins(&self) -> bool {
        !self.held_margins.is_empty()
    }

    /// Keeps `room` pixels at the end of the notebook view, below the last note, for a control there. The room is
    /// the end of the last note view's bottom margin when that margin is at least as tall as the room; otherwise
    /// the notebook view goes on below the last note view by as much as the room needs. The viewport anchor keeps
    /// its block where it was on screen.
    pub fn set_room_below_last_note(&mut self, room: u32) {
        self.room_below_last_note = room;
        self.place_again(Anchoring::KeepWhatIsOnScreen);
    }

    /// Changes the room kept at the end as [`Self::set_room_below_last_note`] does, and where the notebook view would
    /// then end above the bottom of the viewport, has it go on past its end as far as that, so that the viewport stays
    /// where it is. Gives how far past its end it goes on, which [`Self::set_room_past_end`] takes away again.
    pub fn set_room_below_last_note_keeping_viewport(&mut self, room: u32) -> u32 {
        self.room_below_last_note = room;
        self.room_past_end = 0;
        let largest = self
            .placing()
            .place()
            .notebook_height
            .saturating_sub(u64::from(self.viewport_height));
        let position = self.viewport_position().max(0).unsigned_abs();
        let room_past_end = u32::try_from(position.saturating_sub(largest)).unwrap_or(u32::MAX);
        self.set_room_past_end(room_past_end);
        room_past_end
    }

    /// Has the notebook view go on `room` pixels past its end. The viewport anchor keeps its block where it was on
    /// screen, as far as that end allows.
    pub fn set_room_past_end(&mut self, room: u32) {
        self.room_past_end = room;
        self.place_again(Anchoring::KeepWhatIsOnScreen);
    }

    pub(crate) fn hold_margins_of(&mut self, note: NoteId) {
        let holds_no_block = self
            .notes
            .iter()
            .any(|entry| entry.id == note && entry.block_count == 0);
        if !self.margins_held
            || holds_no_block
            || self.held_margins.iter().any(|held| held.note == note)
        {
            return;
        }
        if let Some(held) = self.placing().margins_now(note) {
            self.held_margins.push(held);
        }
    }
}
