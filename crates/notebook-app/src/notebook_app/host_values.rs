use drawing::Colour;
use host_contract::{HostState, PointerKind};
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::environment::paper;
use crate::shell::NotebookShell;

const PAPER: &str = "paper";

#[derive(Clone, Copy, Debug)]
pub(super) struct HostValues {
    pub(super) state: Reactive<Option<HostState>>,
    pub(super) paper: Derived<Option<Colour>>,
    pub(super) primary_pointer: Derived<PointerKind>,
}

impl HostValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        let state = Reactive::new("host state", shell.host_state());
        Self {
            state,
            paper: derived(PAPER, move || state.get().map(paper)),
            primary_pointer: derived("primary pointer", move || {
                state.with(|state| {
                    state.map_or(PointerKind::Mouse, |state| state.abilities.primary_pointer)
                })
            }),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.state.set(shell.host_state());
    }

    pub(super) fn runs_of(self, name: &str) -> Option<u64> {
        (name == PAPER).then(|| self.paper.runs())
    }
}
