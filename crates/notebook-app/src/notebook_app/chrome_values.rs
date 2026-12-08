use interface_kit::{View, column};
use reactive_values::Reactive;

use super::{AppNews, WHOLE_AREA};
use crate::shell::{CoveredTopFade, NotebookShell, StripBottomFade};

#[derive(Clone, Copy, Debug)]
pub(super) struct ChromeValues {
    strip_bottom: Reactive<Option<StripBottomFade>>,
    covered_top: Reactive<Option<CoveredTopFade>>,
}

impl ChromeValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        Self {
            strip_bottom: Reactive::new("strip bottom fade", shell.strip_bottom_fade()),
            covered_top: Reactive::new("covered top fade", shell.covered_top_fade()),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.strip_bottom.set(shell.strip_bottom_fade());
        self.covered_top.set(shell.covered_top_fade());
    }

    pub(super) fn strip_bottom_view(self) -> View<AppNews> {
        column(Vec::new())
            .named("strip bottom fade")
            .draw_from(self.strip_bottom, |fade, context, display_list| {
                if let Some(fade) = fade {
                    fade.draw(context.size(), display_list);
                }
            })
            .style(WHOLE_AREA)
    }

    pub(super) fn covered_top_view(self) -> View<AppNews> {
        column(Vec::new())
            .named("covered top fade")
            .draw_from(self.covered_top, |fade, context, display_list| {
                if let Some(fade) = fade {
                    fade.draw(context.size(), display_list);
                }
            })
            .style(WHOLE_AREA)
    }
}
