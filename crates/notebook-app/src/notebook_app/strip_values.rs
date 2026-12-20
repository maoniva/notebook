use drawing::Colour;
use interface_kit::{PanesPlace, View, column};
use reactive_values::{Derived, Reactive, Readable, derived};

use super::host_values::HostValues;
use super::{AppNews, WHOLE_AREA};
use crate::environment::paper;
use crate::shell::{NotebookShell, StripBottomFade, StripListFades};

#[derive(Clone, Copy, Debug)]
pub(super) struct StripValues {
    pub(super) place: PanesPlace,
    pub(super) holds_sidebars: Reactive<bool>,
    pub(super) paper: Derived<Option<Colour>>,
    pub(super) list_fades: Derived<Option<StripListFades>>,
    bottom_fade: Derived<Option<StripBottomFade>>,
}

impl StripValues {
    pub(super) fn of(shell: &NotebookShell, place: PanesPlace, host: HostValues) -> Self {
        let holds_sidebars = Reactive::new("sidebars on strip", shell.sidebars_on_strip());
        let state_on_strip = move || host.state.get().filter(|_| holds_sidebars.get());
        Self {
            place,
            holds_sidebars,
            paper: derived("strip paper", move || state_on_strip().as_ref().map(paper)),
            list_fades: derived("strip list fades", move || {
                StripListFades::over_list_on(place, &state_on_strip()?)
            }),
            bottom_fade: derived("strip bottom fade", move || {
                state_on_strip()
                    .as_ref()
                    .map(StripBottomFade::over_notebook_view)
            }),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.holds_sidebars.set(shell.sidebars_on_strip());
    }

    pub(super) fn bottom_fade_view(self) -> View<AppNews> {
        column(Vec::new())
            .named("strip bottom fade")
            .draw_from(self.bottom_fade, |fade, context, display_list| {
                if let Some(fade) = fade {
                    fade.draw(context.size(), display_list);
                }
            })
            .style(WHOLE_AREA)
    }
}
