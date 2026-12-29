use host_contract::{DayPickers, HostRequest, HostTime, PointerKind};
use interface_kit::{CalendarDay, DialogAnswer, MenuOpenedBy};
use notebook_editor::Action;
use notebook_info_sidebar::{
    NoteActionsItem, NoteActionsOpening, NoteActionsOverlay, NoteActionsShows, NoteDates,
    WRITTEN_DATE_SET,
};
use notebook_model::NoteId;
use notebook_notes_sidebar::{NoteDialogAsks, NotesSidebarDialog, NotesSidebarDialogAnswer};

use super::NotebookShell;
use super::following_focus::NOTEBOOK_VIEW;

impl NotebookShell {
    pub(super) fn open_note_actions_menu(&mut self, note: NoteId, by_key: bool) {
        self.open_note_actions(note, by_key, OpenedActions::Menu);
    }

    /// Carries out the item chosen in a note's actions menu, which closes it.
    pub fn choose_note_action(&mut self, item: NoteActionsItem) {
        let Some(open) = self.sidebars.note_actions.as_ref() else {
            return;
        };
        let note = open.note;
        let by_key = matches!(&open.shows, NoteActionsShows::Menu(shown) if shown.opened_by == MenuOpenedBy::Key);
        let time = self.last_event_time;
        match item {
            NoteActionsItem::SetWrittenDate => {
                self.open_note_actions(note, by_key, OpenedActions::Calendar);
            }
            NoteActionsItem::ClearWrittenDate => {
                self.sidebars.note_actions = None;
                self.set_written_day(note, None, time);
            }
            NoteActionsItem::DeleteNote => {
                self.sidebars.note_actions = None;
                self.ask_before_deleting_from_note_actions(note, time);
            }
            NoteActionsItem::Date => {}
        }
    }

    /// Forgets a note's actions menu once it closed, unless a choice in it opened the calendar or a dialog.
    pub fn close_note_actions_menu(&mut self) {
        self.close_note_actions_showing(|shows| matches!(shows, NoteActionsShows::Menu(_)));
    }

    /// Forgets the calendar or the platform's day picker of a note's written day once it was cancelled.
    pub fn cancel_written_date(&mut self) {
        let closes_day_picker = self.written_date_day_picker_shows();
        self.close_note_actions_showing(|shows| {
            matches!(
                shows,
                NoteActionsShows::Calendar(_) | NoteActionsShows::DayPicker(_)
            )
        });
        if closes_day_picker {
            self.take_typing_back();
        }
    }

    pub(super) fn close_note_actions(&mut self) {
        self.close_note_actions_showing(|shows| !shows.is_over_everything());
    }

    fn close_note_actions_showing(&mut self, closes: impl Fn(&NoteActionsShows) -> bool) {
        if (self.sidebars.note_actions.as_ref()).is_some_and(|open| closes(&open.shows)) {
            self.sidebars.note_actions = None;
            self.requests.push(HostRequest::Frame);
        }
    }

    /// Sets the written day the calendar or the platform's day picker of a note's actions set, which closes it. A note
    /// that is gone by then gets none.
    pub fn set_written_date(&mut self, day: CalendarDay) {
        let closes_day_picker = self.written_date_day_picker_shows();
        let Some(open) = self.sidebars.note_actions.take() else {
            return;
        };
        if self.library.note_summary(open.note).is_some() {
            let time = self.last_event_time;
            self.set_written_day(open.note, Some(day.days_since_epoch()), time);
        }
        if closes_day_picker {
            self.take_typing_back();
        }
        self.requests.push(HostRequest::Frame);
    }

    fn written_date_day_picker_shows(&self) -> bool {
        (self.sidebars.note_actions.as_ref())
            .is_some_and(|open| matches!(open.shows, NoteActionsShows::DayPicker(_)))
    }

    fn take_typing_back(&mut self) {
        if self.focus_is_on(NOTEBOOK_VIEW) {
            self.start_text_input();
        }
    }

    /// Carries out the answer of the dialog of a note's actions, which closes it.
    pub fn answer_note_actions_dialog(&mut self, answer: &DialogAnswer) {
        let Some(open) = self.sidebars.note_actions.take() else {
            return;
        };
        let time = self.last_event_time;
        if let Some(asks) = self.sidebars.note_actions_asks.take() {
            let dialog = NotesSidebarDialog::note(asks);
            if let Some(NotesSidebarDialogAnswer::Note(Some(asks))) = dialog.answer_of(answer) {
                self.carry_out_note_dialog(&asks, time);
            }
        } else if let Some(day) = answer.day.filter(|_| answer.button == WRITTEN_DATE_SET) {
            self.set_written_day(open.note, Some(day.days_since_epoch()), time);
        }
        self.take_typing_back();
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn forget_note_actions_of_header_gone(&mut self) {
        let Some(note) = self.sidebars.note_actions.as_ref().map(|open| open.note) else {
            return;
        };
        let header_shows = self.info_sidebar_shows()
            && (self.sidebars.info.as_ref())
                .is_some_and(|info| info.note_actions_button(note).is_some());
        if !header_shows {
            self.sidebars.note_actions = None;
            self.sidebars.note_actions_asks = None;
        }
    }

    fn set_written_day(&mut self, note: NoteId, day: Option<i32>, time: HostTime) {
        self.end_composition_for_own_change();
        self.apply_action(Action::SetWrittenDay { note, day }, time);
        self.requests.push(HostRequest::Frame);
    }

    fn ask_before_deleting_from_note_actions(&mut self, note: NoteId, time: HostTime) {
        let preview = self
            .library
            .note_summary(note)
            .map(|summary| summary.preview.clone());
        match preview {
            Some(Some(preview)) => {
                let asks = NoteDialogAsks::Delete {
                    note,
                    preview: Some(preview),
                };
                self.end_composition_and_stop_text_input();
                self.sidebars.note_actions = Some(NoteActionsOverlay {
                    note,
                    shows: NoteActionsShows::Dialog(NotesSidebarDialog::note(asks.clone()).content),
                });
                self.sidebars.note_actions_asks = Some(asks);
                self.requests.push(HostRequest::Frame);
            }
            Some(None) => {
                self.end_composition_for_own_change();
                self.delete_note(note, time);
            }
            None => {}
        }
    }

    fn open_note_actions(&mut self, note: NoteId, by_key: bool, opened: OpenedActions) {
        let Some(state) = &self.host_state else {
            return;
        };
        let Some(from) =
            (self.sidebars.info.as_ref()).and_then(|info| info.note_actions_button(note))
        else {
            return;
        };
        let Some(summary) = self.library.note_summary(note) else {
            return;
        };
        let dates = NoteDates {
            created: summary.created,
            modified: summary.modified,
            written: summary.written,
        };
        let opening = NoteActionsOpening {
            note,
            from,
            by_key,
            now: self.wall_time(self.last_event_time),
            time_zone: self.sidebars.time_zone.clone(),
        };
        let overlay = match opened {
            OpenedActions::Menu => NoteActionsOverlay::menu(&opening, dates),
            OpenedActions::Calendar if state.abilities.day_pickers == DayPickers::Platform => {
                self.end_composition_and_stop_text_input();
                NoteActionsOverlay::day_picker(&opening, dates)
            }
            OpenedActions::Calendar if state.abilities.primary_pointer == PointerKind::Finger => {
                self.end_composition_and_stop_text_input();
                NoteActionsOverlay::written_date_dialog(&opening, dates)
            }
            OpenedActions::Calendar => NoteActionsOverlay::calendar(&opening, dates),
        };
        self.sidebars.note_actions = Some(overlay);
        self.sidebars.note_actions_asks = None;
        self.requests.push(HostRequest::Frame);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenedActions {
    Menu,
    Calendar,
}
