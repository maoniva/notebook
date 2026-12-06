use geometry::{Point, Rect};
use host_contract::{EventOutcome, HostEvent, HostEventKind, HostRequest, HostTime, PointerEvent};
use interface_kit::{
    ControlId, Dialog, DialogBody, DialogButton, DialogButtonKind, DialogContent, MenuOpened,
};
use notebook_editor::Action;
use notebook_info_sidebar::{
    NoteActionsChoice, NoteActionsOpening, NoteDates, written_date_calendar,
};
use notebook_model::NoteId;

use super::NotebookShell;
use super::dialogs::OpenDialog;
use super::toolbar::theme_for;

pub const CANCEL_BUTTON: u32 = 0;
pub const SET_BUTTON: u32 = 1;

impl NotebookShell {
    pub(super) fn note_actions_button_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> bool {
        let Some(info) = self.sidebars.info.as_mut() else {
            return false;
        };
        let press = info.handle_pointer(pointer);
        if press.redraw {
            self.requests.push(HostRequest::Frame);
        }
        if let Some(note) = press.pressed {
            self.open_note_actions(
                note,
                MenuOpened {
                    by_key: false,
                    time,
                },
                OpenedActions::Menu,
            );
        }
        press.taken
    }

    pub(super) fn open_note_actions_menu_by_key(&mut self, note: NoteId, time: HostTime) {
        self.open_note_actions(note, MenuOpened { by_key: true, time }, OpenedActions::Menu);
    }

    pub(super) fn note_actions_take_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        let response = self
            .sidebars
            .note_actions
            .take_event(event, &mut self.fonts)?;
        if response.redraw {
            self.requests.push(HostRequest::Frame);
        }
        if let Some((note, choice)) = response.choice {
            let by_key = matches!(event.kind, HostEventKind::Key(_));
            self.follow_note_actions_choice(
                note,
                choice,
                MenuOpened {
                    by_key,
                    time: event.time,
                },
            );
        }
        response.taken.then_some(EventOutcome::Handled)
    }

    fn follow_note_actions_choice(
        &mut self,
        note: NoteId,
        choice: NoteActionsChoice,
        opened_by: MenuOpened,
    ) {
        let time = opened_by.time;
        let day = match choice {
            NoteActionsChoice::SetWrittenDate => {
                self.open_note_actions(note, opened_by, OpenedActions::Calendar);
                return;
            }
            NoteActionsChoice::ClearWrittenDate => None,
            NoteActionsChoice::WrittenDaySet(day) => Some(day),
            NoteActionsChoice::DeleteNote => {
                self.take_note_list_ask(notebook_notes_sidebar::NoteListAsk::Delete(note), time);
                return;
            }
        };
        self.end_composition_for_own_change();
        self.apply_action(Action::SetWrittenDay { note, day }, time);
    }

    fn open_note_actions(
        &mut self,
        note: NoteId,
        MenuOpened { by_key, time }: MenuOpened,
        opened: OpenedActions,
    ) {
        let Some(state) = self.host_state else {
            return;
        };
        let Some(from) = self
            .sidebars
            .info
            .as_ref()
            .and_then(|info| info.note_actions_button(note))
        else {
            return;
        };
        let Some(summary) = self.notes().iter().find(|summary| summary.id == note) else {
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
            within: Rect::new(Point::new(0.0, 0.0), state.area.size),
            by_key,
            time,
            now: self.wall_time(time),
            theme: theme_for(state).for_pointer(state.abilities.primary_pointer),
        };
        if opened == OpenedActions::Calendar
            && state.abilities.primary_pointer == host_contract::PointerKind::Finger
        {
            self.show_written_date_dialog(&opening, dates);
            return;
        }
        let actions = &mut self.sidebars.note_actions;
        match opened {
            OpenedActions::Menu => actions.open_menu(opening, dates, &mut self.fonts),
            OpenedActions::Calendar => actions.open_calendar(opening, dates, &mut self.fonts),
        }
        self.requests.push(HostRequest::Frame);
    }
}

impl NotebookShell {
    fn show_written_date_dialog(&mut self, opening: &NoteActionsOpening, dates: NoteDates) {
        let NoteActionsOpening {
            note,
            now,
            theme,
            time,
            ..
        } = *opening;
        let content = DialogContent {
            id: ControlId::new("written date dialog", 0),
            title: "Written Date".to_owned(),
            message: None,
            body: DialogBody::Calendar(Box::new(written_date_calendar(dates, now))),
            buttons: vec![
                DialogButton {
                    key: CANCEL_BUTTON,
                    label: "Cancel".to_owned(),
                    kind: DialogButtonKind::Cancel,
                },
                DialogButton {
                    key: SET_BUTTON,
                    label: "Set".to_owned(),
                    kind: DialogButtonKind::Default,
                },
            ],
        };
        let dialog = Dialog::show(content, theme, time);
        self.show_dialog(OpenDialog::WrittenDate { note, dialog });
    }

    pub(super) fn take_written_date_answer(
        &mut self,
        note: NoteId,
        day: Option<i32>,
        time: HostTime,
    ) {
        if let Some(shown) = self.sidebars.open_dialog.as_mut() {
            shown.dialog_mut().close(time);
        }
        if let Some(day) = day {
            self.end_composition_for_own_change();
            self.apply_action(
                Action::SetWrittenDay {
                    note,
                    day: Some(day),
                },
                time,
            );
        }
        if self.keyboard_focus.focused() == super::keyboard_focus::NOTEBOOK_VIEW {
            self.start_text_input();
        }
        self.requests.push(HostRequest::Frame);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenedActions {
    Menu,
    Calendar,
}
