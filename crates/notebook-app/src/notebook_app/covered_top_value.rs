use interface_kit::{View, column};
use reactive_values::{Derived, Readable, derived};

use super::host_values::HostValues;
use super::{AppNews, WHOLE_AREA};
use crate::shell::CoveredTopFade;

#[derive(Clone, Copy, Debug)]
pub(super) struct CoveredTopValue {
    fade: Derived<Option<CoveredTopFade>>,
}

impl CoveredTopValue {
    pub(super) fn of(host: HostValues) -> Self {
        Self {
            fade: derived("covered top fade", move || {
                CoveredTopFade::where_covered(&host.state.get()?)
            }),
        }
    }

    pub(super) fn view(self) -> View<AppNews> {
        column(Vec::new())
            .named("covered top fade")
            .draw_from(self.fade, |fade, context, display_list| {
                if let Some(fade) = fade {
                    fade.draw(context.size(), display_list);
                }
            })
            .style(WHOLE_AREA)
    }
}
