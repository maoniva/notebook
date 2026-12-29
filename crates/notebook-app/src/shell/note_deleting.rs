use geometry::Point;
use host_contract::{HostRequest, HostTime};
use notebook_editing::SelectionsOfDeletion;
use notebook_editor::{Action, NamedAction, NoteListShows};
use notebook_model::{NoteId, Time};
use notebook_notes_sidebar::{
    NoteDialogAsks, NoteListAsk, NoteRowMenu, NoteRowMenuItem, NoteRowMenuOffers,
    NotesSidebarDialog,
};
use notebook_store::NoteSummary;

use super::NotebookShell;
use super::view::note_entry;

impl NotebookShell {
    pub(super) fn take_note_list_ask(&mut self, ask: NoteListAsk, time: HostTime) {
        self.carry_out_note_list_ask(ask, NotesSidebarDialog::note, time);
    }

    fn carry_out_note_list_ask(
        &mut self,
        ask: NoteListAsk,
        dialog_that_asks: fn(NoteDialogAsks) -> NotesSidebarDialog,
        time: HostTime,
    ) {
        self.end_composition_for_own_change();
        match ask {
            NoteListAsk::Delete(note) => match self
                .note_summary(note)
                .map(|summary| summary.preview.clone())
            {
                Some(Some(preview)) => {
                    self.show_notes_sidebar_dialog(dialog_that_asks(NoteDialogAsks::Delete {
                        note,
                        preview: Some(preview),
                    }));
                }
                Some(None) => self.delete_note(note, time),
                None => {}
            },
            NoteListAsk::Restore(note) => self.restore_note(note, time),
            NoteListAsk::DeletePermanently(note) => {
                let preview = self
                    .library
                    .deleted_notes()
                    .iter()
                    .find(|deleted| deleted.summary.id == note)
                    .map(|deleted| deleted.summary.preview.clone());
                if let Some(preview) = preview {
                    self.show_notes_sidebar_dialog(dialog_that_asks(
                        NoteDialogAsks::DeletePermanently { note, preview },
                    ));
                }
            }
            NoteListAsk::Menu { row, note, at } => self.open_note_row_menu(row, note, at),
            NoteListAsk::Move { note, to } => self.move_note(note, to, time),
            NoteListAsk::Copy { note, to } => self.copy_note(note, to, time),
            NoteListAsk::Duplicate(note) => self.duplicate_note(note, time),
        }
    }

    pub(super) fn carry_out_note_dialog(&mut self, asks: &NoteDialogAsks, time: HostTime) {
        match *asks {
            NoteDialogAsks::Delete { note, .. } => self.delete_note(note, time),
            NoteDialogAsks::DeletePermanently { note, .. } => {
                self.delete_notes_for_good(&[note], time);
            }
            NoteDialogAsks::DeleteAll => {
                let every: Vec<NoteId> = self
                    .library
                    .deleted_notes()
                    .iter()
                    .map(|deleted| deleted.summary.id)
                    .collect();
                self.delete_notes_for_good(&every, time);
            }
        }
    }

    pub(super) fn follow_note_list_shows(&mut self, before: NoteListShows, time: HostTime) {
        let shows = self.model.note_list_shows();
        if shows == before {
            return;
        }
        if shows == NoteListShows::RecentlyDeleted {
            self.save(time);
            self.library.read_deleted_notes();
        }
        self.keep_note_list_in_place(time);
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn note_summary(&self, note: NoteId) -> Option<&NoteSummary> {
        self.library
            .notebook()?
            .notes
            .iter()
            .find(|summary| summary.id == note)
    }

    pub(super) fn delete_note(&mut self, note: NoteId, time: HostTime) {
        let before = self.selection_with_its_notes();
        self.take_note_out(note, time, |shell, wall_time| {
            let after = shell.selection_with_its_notes();
            let selections = before
                .zip(after)
                .map(|(before, after)| SelectionsOfDeletion { before, after });
            shell.library.delete_note(note, selections, wall_time)
        });
    }

    pub(super) fn take_note_out(
        &mut self,
        note: NoteId,
        time: HostTime,
        take_out: impl FnOnce(&mut Self, Time) -> bool,
    ) {
        let Some(summary) = self.note_summary(note) else {
            return;
        };
        let is_blank = summary.preview.is_none();
        let neighbour = self.neighbour_of(note);
        if neighbour.is_none() && is_blank {
            return;
        }
        if let Some(neighbour) = neighbour.filter(|_| self.selection_touches(note)) {
            self.apply_action(Action::GoFromNoteTakenOut(neighbour), time);
        }
        let wall_time = self.wall_time(time);
        if take_out(self, wall_time) {
            self.follow_note_taken_out(note, neighbour, time);
        }
        self.after_notes_changed(time);
    }

    pub(super) fn neighbour_of(&self, note: NoteId) -> Option<NoteId> {
        let notes = &self.library.notebook()?.notes;
        let place = notes.iter().position(|summary| summary.id == note)?;
        let neighbour = notes
            .get(place + 1)
            .or_else(|| notes.get(place.checked_sub(1)?));
        neighbour.map(|summary| summary.id)
    }

    pub(super) fn follow_note_taken_out(
        &mut self,
        note: NoteId,
        neighbour: Option<NoteId>,
        time: HostTime,
    ) {
        self.read_where_no_block_is_loaded(neighbour);
        self.let_go_of_layouts_not_loaded();
        self.bring_view_up_to_date();
        if let Some(view) = self.view.as_mut() {
            view.remove_note(note);
        }
        let only_note = self.notes().first().map(|first| first.id);
        if let Some(blank) = only_note.filter(|_| neighbour.is_none()) {
            self.apply_action(Action::GoFromNoteTakenOut(blank), time);
        }
    }

    fn restore_note(&mut self, note: NoteId, time: HostTime) {
        let kept = self.block_kept_on_screen();
        if !self.library.restore_note(note, kept, self.wall_time(time)) {
            return;
        }
        self.show_note_joined(note, time);
        self.after_notes_changed(time);
    }

    pub(super) fn show_note_joined(&mut self, note: NoteId, time: HostTime) {
        if self.put_note_in_view(note, time) {
            self.apply_action(Action::Named(NamedAction::ShowNotes), time);
            self.apply_action(Action::GoToNote(note), time);
        }
    }

    pub(super) fn put_note_in_view(&mut self, note: NoteId, time: HostTime) -> bool {
        let placed = self.library.notebook().and_then(|notebook| {
            let index = notebook
                .notes
                .iter()
                .position(|summary| summary.id == note)?;
            Some((index, notebook.notes[index].clone()))
        });
        let (Some((index, summary)), Some(state)) = (placed, self.host_state.as_ref()) else {
            return false;
        };
        let environment = self.text_layout_environment(state);
        let saved_heights_hold = self.launch_environment == Some(environment);
        if let Some(view) = self.view.as_mut() {
            view.insert_note_entry(index, note_entry(&summary, environment, saved_heights_hold));
        }
        self.let_go_of_layouts_not_loaded();
        self.bring_view_up_to_date();
        if let Some(note_list) = self.sidebars.note_list.as_mut() {
            note_list.glide_in(note, time);
        }
        true
    }

    fn delete_notes_for_good(&mut self, notes: &[NoteId], time: HostTime) {
        self.library
            .delete_notes_for_good(notes, self.wall_time(time));
        self.after_notes_changed(time);
    }

    pub(super) fn after_notes_changed(&mut self, time: HostTime) {
        self.save(time);
        self.report_own_change(false);
        self.keep_note_list_in_place(time);
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn selection_touches(&self, note: NoteId) -> bool {
        let Some(selection) = self.model.text_selection() else {
            return false;
        };
        let loaded_note = |block| {
            self.library
                .loaded_note_block(block)
                .map(|note_block| note_block.note)
        };
        let head_note = loaded_note(selection.head.block).or_else(|| {
            self.selection_head_note
                .and_then(|known| known.note_of(selection.head.block))
        });
        head_note == Some(note) || loaded_note(selection.anchor.block) == Some(note)
    }

    fn open_note_row_menu(&mut self, row: u64, note: NoteId, at: Point) {
        let deleted = self.model.note_list_shows() == NoteListShows::RecentlyDeleted;
        let current = self.library.notebook().map(|notebook| notebook.id);
        let mut other_notebooks = self.library.notebooks();
        other_notebooks.retain(|notebook| Some(notebook.id) != current);
        let offers = if deleted {
            NoteRowMenuOffers::Deleted
        } else {
            NoteRowMenuOffers::Note { other_notebooks }
        };
        let preview = if deleted {
            self.library
                .deleted_notes()
                .iter()
                .find(|deleted| deleted.summary.id == note)
                .map(|deleted| deleted.summary.preview.clone())
        } else {
            self.note_summary(note)
                .map(|summary| summary.preview.clone())
        };
        let Some(preview) = preview else {
            return;
        };
        self.sidebars.note_row_menu = Some(NoteRowMenu {
            row,
            note,
            label: preview.unwrap_or_else(|| "New Note".to_owned()),
            offers,
            at,
        });
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn choose_in_note_row_menu(&mut self, item: NoteRowMenuItem) {
        let ask = self
            .sidebars
            .note_row_menu
            .take()
            .and_then(|menu| menu.ask_of(item));
        if let Some(ask) = ask {
            self.carry_out_note_list_ask(
                ask,
                NotesSidebarDialog::note_from_row_menu,
                self.last_event_time,
            );
        }
        self.requests.push(HostRequest::Frame);
    }

    /// Forgets the menu open on a row of the note list once it closes, or once its row has left the list.
    pub fn forget_note_row_menu(&mut self) {
        if self.sidebars.note_row_menu.take().is_some() {
            self.requests.push(HostRequest::Frame);
        }
    }
}
