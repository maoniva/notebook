use interface_kit::{PanesPlace, View, column};
use notebook_notes_sidebar::StripBacking;
use reactive_values::{Derived, Reactive, Readable, derived};

use super::host_values::HostValues;
use super::{AppNews, WHOLE_AREA};
use crate::shell::{NotebookShell, StripBottomFade, StripListFades, strip_backing};

const STRIP_BOTTOM_FADE: &str = "strip bottom fade";
const STRIP_BACKING: &str = "strip backing";
const STRIP_LIST_FADES: &str = "strip list fades";

#[derive(Clone, Copy, Debug)]
pub(super) struct StripValues {
    pub(super) place: PanesPlace,
    pub(super) holds_sidebars: Reactive<bool>,
    pub(super) backing: Derived<Option<StripBacking>>,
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
            backing: derived(STRIP_BACKING, move || state_on_strip().map(strip_backing)),
            list_fades: derived(STRIP_LIST_FADES, move || {
                StripListFades::over_list_on(place, state_on_strip()?)
            }),
            bottom_fade: derived(STRIP_BOTTOM_FADE, move || {
                state_on_strip().map(StripBottomFade::over_notebook_view)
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

    pub(super) fn runs_of(self, name: &str) -> Option<u64> {
        match name {
            STRIP_BOTTOM_FADE => Some(self.bottom_fade.runs()),
            STRIP_BACKING => Some(self.backing.runs()),
            STRIP_LIST_FADES => Some(self.list_fades.runs()),
            _ => None,
        }
    }
}
