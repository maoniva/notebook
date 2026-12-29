use drawing::Colour;
use interface_kit::{BottomFade, PanesPlace, View, bottom_fade};
use reactive_values::{Derived, Reactive, Readable, derived};

use super::AppNews;
use super::host_values::HostValues;
use crate::environment::paper;
use crate::shell::{NotebookShell, strip_bottom_fade};

#[derive(Clone, Copy, Debug)]
pub(super) struct StripValues {
    pub(super) place: PanesPlace,
    pub(super) holds_sidebars: Reactive<bool>,
    pub(super) paper: Derived<Option<Colour>>,
    bottom_fade: Derived<Option<BottomFade>>,
}

impl StripValues {
    pub(super) fn of(shell: &NotebookShell, place: PanesPlace, host: HostValues) -> Self {
        let holds_sidebars = Reactive::new("sidebars on strip", shell.sidebars_on_strip());
        let state_on_strip = move || host.state.get().filter(|_| holds_sidebars.get());
        Self {
            place,
            holds_sidebars,
            paper: derived("strip paper", move || state_on_strip().as_ref().map(paper)),
            bottom_fade: derived("strip bottom fade", move || {
                state_on_strip().as_ref().map(strip_bottom_fade)
            }),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.holds_sidebars.set(shell.sidebars_on_strip());
    }

    pub(super) fn bottom_fade_view(self) -> View<AppNews> {
        bottom_fade(self.bottom_fade)
    }
}
