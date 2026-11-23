use geometry::{Point, Rect};
use host_contract::{EventOutcome, HostEvent, HostEventKind, HostRequest, HostTime, PointerEvent};
use notebook_editor::Action;
use notebook_info_sidebar::{NoteActionsChoice, NoteActionsOpening, NoteDates};
use notebook_model::NoteId;

use super::NotebookApp;
use super::toolbar::theme_for;

impl NotebookApp {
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
            self.open_note_actions(note, (false, time), OpenedActions::Menu);
        }
        press.taken
    }

    pub(super) fn open_note_actions_menu_by_key(&mut self, note: NoteId, time: HostTime) {
        self.open_note_actions(note, (true, time), OpenedActions::Menu);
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
            self.follow_note_actions_choice(note, choice, (by_key, event.time));
        }
        response.taken.then_some(EventOutcome::Handled)
    }

    fn follow_note_actions_choice(
        &mut self,
        note: NoteId,
        choice: NoteActionsChoice,
        (by_key, time): (bool, HostTime),
    ) {
        let day = match choice {
            NoteActionsChoice::SetWrittenDate => {
                self.open_note_actions(note, (by_key, time), OpenedActions::Calendar);
                return;
            }
            NoteActionsChoice::ClearWrittenDate => None,
            NoteActionsChoice::WrittenDaySet(day) => Some(day),
        };
        self.end_composition_for_own_change();
        self.apply_action(Action::SetWrittenDay { note, day }, time);
    }

    fn open_note_actions(
        &mut self,
        note: NoteId,
        (by_key, time): (bool, HostTime),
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
        };
        let theme = theme_for(state).for_pointer(state.abilities.primary_pointer);
        let now = self.wall_time(time);
        let actions = &mut self.sidebars.note_actions;
        match opened {
            OpenedActions::Menu => actions.open_menu(opening, (dates, now), theme, &mut self.fonts),
            OpenedActions::Calendar => {
                actions.open_calendar(opening, (dates, now), theme, &mut self.fonts);
            }
        }
        self.requests.push(HostRequest::Frame);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenedActions {
    Menu,
    Calendar,
}
