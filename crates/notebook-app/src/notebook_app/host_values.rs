use drawing::Colour;
use host_contract::{HostState, PointerKind, Sheets};
use interface_kit::Theme;
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::environment::paper;
use crate::shell::NotebookShell;

#[derive(Clone, Copy, Debug)]
pub(super) struct HostValues {
    pub(super) state: Reactive<Option<HostState>>,
    pub(super) paper: Derived<Option<Colour>>,
    pub(super) primary_pointer: Derived<PointerKind>,
    pub(super) kit_theme: Derived<Theme>,
    pub(super) shows_sheets: Derived<bool>,
}

impl HostValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        let state = Reactive::new("host state", shell.host_state().cloned());
        Self {
            state,
            paper: derived("paper", move || {
                state.with(|state| state.as_ref().map(paper))
            }),
            primary_pointer: derived("primary pointer", move || {
                state.with(|state| {
                    state
                        .as_ref()
                        .map_or(PointerKind::Mouse, |state| state.abilities.primary_pointer)
                })
            }),
            kit_theme: derived("kit theme", move || {
                state.with(|state| state.as_ref().map_or(Theme::LIGHT, Theme::for_host))
            }),
            shows_sheets: derived("host shows sheets", move || {
                state.with(|state| {
                    state
                        .as_ref()
                        .is_some_and(|state| state.abilities.sheets == Sheets::Shown)
                })
            }),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.state.set_when_changed(
            |held| held.as_ref() == shell.host_state(),
            || shell.host_state().cloned(),
        );
    }
}
