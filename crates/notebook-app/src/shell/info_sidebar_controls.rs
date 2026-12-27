use host_contract::{HostRequest, HostState, HostTime};
use notebook_editor::{Action, NamedAction, OpenSidebars};
use notebook_info_sidebar::{
    InfoSidebarControl, InfoSidebarControls, InfoSidebarSwitch, PRESSED_SWITCH_LABEL_SHOWS_FOR,
    PressedSwitchLabel, capitals_words, spell_check_words,
};

use super::NotebookShell;
use crate::environment::paper;

const NO_SIDEBAR_OPEN: OpenSidebars = OpenSidebars {
    notes: false,
    info: false,
};

/// Whether the settings pane opens once the strip has slid to the notebook view, as Appearance asks on a phone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsPaneAfterSlide {
    /// It does not.
    #[default]
    NotAsked,
    /// It does, unless the strip goes elsewhere, or the pane opens or closes, first.
    Asked,
}

impl NotebookShell {
    pub(super) fn info_sidebar_controls_in(&self, state: &HostState) -> InfoSidebarControls {
        InfoSidebarControls {
            covered_bottom: state.area.covered.bottom,
            paper: paper(state),
            spell_check: self.switch_with_a_checker(self.checks_spelling()),
            capitals: self.switch_with_a_checker(self.capitalizes_sentences()),
            label: self.sidebars.pressed_switch_label,
        }
    }

    fn switch_with_a_checker(&self, on: bool) -> InfoSidebarSwitch {
        match (self.has_spell_checker(), on) {
            (false, _) => InfoSidebarSwitch::NotOnThisHost,
            (true, false) => InfoSidebarSwitch::Off,
            (true, true) => InfoSidebarSwitch::On,
        }
    }

    /// Does what a press on one of the info sidebar controls, or a key on it, does: a switch turns what it
    /// names on or off and says so above the controls for a moment, and Appearance opens the settings pane.
    pub fn press_info_sidebar_control(&mut self, control: InfoSidebarControl) {
        match control {
            InfoSidebarControl::SpellCheck => {
                self.press_switch(NamedAction::ToggleCheckSpelling, |shell| {
                    spell_check_words(shell.checks_spelling())
                });
            }
            InfoSidebarControl::Capitals => {
                self.press_switch(NamedAction::ToggleCapitalizeSentences, |shell| {
                    capitals_words(shell.capitalizes_sentences())
                });
            }
            InfoSidebarControl::Appearance => self.press_appearance(),
        }
        self.requests.push(HostRequest::Frame);
    }

    fn press_switch(&mut self, toggles: NamedAction, words_now: fn(&Self) -> &'static str) {
        let time = self.last_event_time;
        let _ = self.run_action(toggles, time);
        let words = words_now(self);
        self.sidebars.pressed_switch_label = Some(PressedSwitchLabel { words, shown: true });
        self.wakes.pressed_switch_label = Some(HostTime(time.0 + PRESSED_SWITCH_LABEL_SHOWS_FOR));
    }

    fn press_appearance(&mut self) {
        let time = self.last_event_time;
        if self.sidebars_on_strip() {
            self.end_composition_for_own_change();
            self.apply_action(Action::SettleSidebars(NO_SIDEBAR_OPEN), time);
            self.sidebars.settings_pane_after_slide = SettingsPaneAfterSlide::Asked;
        } else {
            let _ = self.run_action(NamedAction::ToggleSettingsPane, time);
        }
    }

    pub(super) const fn forget_pressed_switch_label(&mut self) {
        self.sidebars.pressed_switch_label = None;
        self.wakes.pressed_switch_label = None;
    }

    pub(super) const fn forget_settings_pane_after_slide(&mut self) {
        self.sidebars.settings_pane_after_slide = SettingsPaneAfterSlide::NotAsked;
    }

    pub(super) fn fade_pressed_switch_label_if_due(&mut self, time: HostTime) -> bool {
        let due = self.wakes.pressed_switch_label_is_due(time);
        if let Some(label) = self.sidebars.pressed_switch_label.as_mut().filter(|_| due) {
            label.shown = false;
        }
        due
    }

    pub(super) fn open_settings_pane_once_the_strip_rests(&mut self, time: HostTime) {
        if self.sidebars.settings_pane_after_slide == SettingsPaneAfterSlide::NotAsked {
            return;
        }
        if self.model.open_sidebars() != NO_SIDEBAR_OPEN {
            self.forget_settings_pane_after_slide();
        } else if self.strip_rests_on_the_notebook_view() {
            self.wakes.settings_pane_after_slide = Some(time);
        }
    }

    pub(super) fn open_settings_pane_if_due(&mut self, time: HostTime) -> bool {
        let opens = self.wakes.settings_pane_after_slide_is_due(time)
            && std::mem::take(&mut self.sidebars.settings_pane_after_slide)
                == SettingsPaneAfterSlide::Asked
            && !self.model.settings_pane_open();
        if opens {
            let _ = self.run_action(NamedAction::ToggleSettingsPane, time);
        }
        opens
    }
}
