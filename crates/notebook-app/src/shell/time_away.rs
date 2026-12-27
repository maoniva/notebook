use std::time::Duration;

use host_contract::{HostTime, PointerKind};
use interface_kit::FocusCause;
use notebook_editor::{Action, NamedAction};
use notebook_model::Time;
use notebook_store::LaunchPlace;

use super::NotebookShell;
use super::following_focus::NOTEBOOK_VIEW;

const TIME_AWAY_THAT_OPENS_A_NEW_NOTE: Duration = Duration::from_mins(5);

#[derive(Debug, Default)]
pub(super) struct TimeAway {
    pub(super) close_deadline: Option<HostTime>,
    left_running_at: Option<Time>,
    launch_opens_at_a_new_note: bool,
}

impl NotebookShell {
    pub(super) fn choose_launch_place(&mut self, now: Time) -> LaunchPlace {
        let last_in_use = self.library.last_in_use_at_open();
        self.time_away.launch_opens_at_a_new_note = was_away_long_enough(last_in_use, now);
        if self.time_away.launch_opens_at_a_new_note {
            LaunchPlace::NotebookEnd
        } else {
            LaunchPlace::WhereItWas
        }
    }

    pub(super) const fn forget_opening_at_a_new_note(&mut self) {
        self.time_away.launch_opens_at_a_new_note = false;
    }

    pub(super) fn open_at_a_new_note_after_launch(&mut self) {
        if self.view.is_some() && std::mem::take(&mut self.time_away.launch_opens_at_a_new_note) {
            self.apply_action(Action::Named(NamedAction::NewNote), self.last_event_time);
        }
    }

    pub(super) fn leave(&mut self, time: HostTime) {
        self.time_away.left_running_at = Some(self.wall_time(time));
        self.save_on_leaving(time);
    }

    pub(super) fn come_back(&mut self, time: HostTime) {
        let left_at = self.time_away.left_running_at.take();
        self.library.note_coming_back();
        if self.has_a_finger_as_primary_pointer()
            && was_away_long_enough(left_at, self.wall_time(time))
        {
            self.open_at_a_new_note_on_return(time);
        }
    }

    fn has_a_finger_as_primary_pointer(&self) -> bool {
        (self.host_state.as_ref())
            .is_some_and(|state| state.abilities.primary_pointer == PointerKind::Finger)
    }

    fn open_at_a_new_note_on_return(&mut self, time: HostTime) {
        self.close_menus_and_dialogs_of_sidebars();
        self.apply_action(Action::CloseSettingsPane, time);
        self.ask_for_focus(NOTEBOOK_VIEW, FocusCause::App);
        self.apply_action(Action::Named(NamedAction::NewNote), time);
        self.jump_strip_to_open_sidebars(super::sidebars::sides_of(self.model.open_sidebars()));
        self.follow_text_column();
    }
}

fn was_away_long_enough(since: Option<Time>, now: Time) -> bool {
    since.is_some_and(|since| now.since(since) >= TIME_AWAY_THAT_OPENS_A_NEW_NOTE)
}
