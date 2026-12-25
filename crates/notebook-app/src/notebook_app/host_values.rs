use drawing::Colour;
use host_contract::{HostState, PointerKind};
use reactive_values::{Derived, Reactive, Readable, derived};

use super::appearance_preview_leaf::AppearancePreviewRoom;
use crate::environment::paper;
use crate::shell::NotebookShell;

#[derive(Clone, Copy, Debug)]
pub(super) struct HostValues {
    pub(super) state: Reactive<Option<HostState>>,
    pub(super) paper: Derived<Option<Colour>>,
    pub(super) primary_pointer: Derived<PointerKind>,
    pub(super) appearance_preview_room: Derived<AppearancePreviewRoom>,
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
            appearance_preview_room: derived("appearance preview room", move || {
                state.with(|state| {
                    state
                        .as_ref()
                        .map_or(AppearancePreviewRoom::NONE, AppearancePreviewRoom::of)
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
