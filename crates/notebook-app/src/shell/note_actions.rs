use host_contract::{HostRequest, HostTime};
use interface_kit::{CalendarDay, DialogAnswer, MenuOpenedBy, TextInputUnderOverlay};
use notebook_editor::Action;
use notebook_info_sidebar::{
    NoteActionsItem, NoteActionsOpening, NoteActionsOverlay, NoteActionsShows, NoteDates,
};
use notebook_model::NoteId;
use notebook_notes_sidebar::{NoteDialogAsks, note_dialog_content};

use super::NotebookShell;
use super::following_focus::NOTEBOOK_VIEW;

/// Where the day picker of a note's written day lies, which the shell learns from what the kit says of the text input
/// under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DayPickerLies {
    /// Beside the Note Actions button, leaving the text input as it is, or no day picker is open.
    #[default]
    BesideTheButton,
    /// Over everything, with no text input going on under it.
    OverEverything,
}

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
                self.open_note_actions(note, by_key, OpenedActions::DayPicker);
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

    /// Forgets a note's actions menu once it closed, unless a choice in it opened the day picker or a dialog.
    pub fn close_note_actions_menu(&mut self) {
        self.close_note_actions_showing(|shows| matches!(shows, NoteActionsShows::Menu(_)));
    }

    /// Forgets the day picker of a note's written day once it was cancelled, and gives the notebook view its text input
    /// back where the day picker stopped it.
    pub fn cancel_written_date(&mut self) {
        self.close_note_actions_showing(|shows| matches!(shows, NoteActionsShows::DayPicker(_)));
        self.take_typing_back();
    }

    pub(super) fn close_note_actions(&mut self) {
        if !self.note_actions_are_over_everything() {
            self.close_note_actions_showing(|_| true);
        }
    }

    pub(super) fn note_actions_are_over_everything(&self) -> bool {
        (self.sidebars.note_actions.as_ref()).is_some_and(|open| match open.shows {
            NoteActionsShows::Menu(_) => false,
            NoteActionsShows::DayPicker(_) => {
                self.sidebars.day_picker_lies == DayPickerLies::OverEverything
            }
            NoteActionsShows::Dialog(_) => true,
        })
    }

    pub(super) fn follow_day_picker_over_text_input(
        &mut self,
        under_overlay: TextInputUnderOverlay,
    ) {
        let day_picker_open = (self.sidebars.note_actions.as_ref())
            .is_some_and(|open| matches!(open.shows, NoteActionsShows::DayPicker(_)));
        if !day_picker_open {
            self.sidebars.day_picker_lies = DayPickerLies::BesideTheButton;
        } else if under_overlay == TextInputUnderOverlay::Stopped {
            self.sidebars.day_picker_lies = DayPickerLies::OverEverything;
        }
    }

    fn close_note_actions_showing(&mut self, closes: impl Fn(&NoteActionsShows) -> bool) {
        if (self.sidebars.note_actions.as_ref()).is_some_and(|open| closes(&open.shows)) {
            self.sidebars.note_actions = None;
            self.requests.push(HostRequest::Frame);
        }
    }

    /// Sets the written day the day picker of a note's actions set, which closes it, and gives the notebook view its
    /// text input back where the day picker stopped it.
    pub fn set_written_day_picked(&mut self, day: CalendarDay) {
        let Some(open) = self.sidebars.note_actions.take() else {
            return;
        };
        let time = self.last_event_time;
        self.set_written_day(open.note, Some(day.days_since_epoch()), time);
        self.take_typing_back();
    }

    pub(super) fn take_typing_back(&mut self) {
        if self.focus_is_on(NOTEBOOK_VIEW) {
            self.start_text_input();
        }
    }

    /// Carries out the answer of the dialog of a note's actions, which closes it.
    pub fn answer_note_actions_dialog(&mut self, answer: &DialogAnswer) {
        if self.sidebars.note_actions.take().is_none() {
            return;
        }
        let time = self.last_event_time;
        let asked = self.sidebars.note_actions_asks.take();
        if let Some(confirmed) = asked.and_then(|asks| asks.confirmed_by(answer)) {
            self.carry_out_note_dialog(&confirmed, time);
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
                    shows: NoteActionsShows::Dialog(note_dialog_content(&asks)),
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
            OpenedActions::DayPicker => NoteActionsOverlay::day_picker(&opening, dates),
        };
        self.sidebars.note_actions = Some(overlay);
        self.sidebars.note_actions_asks = None;
        self.requests.push(HostRequest::Frame);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenedActions {
    Menu,
    DayPicker,
}
