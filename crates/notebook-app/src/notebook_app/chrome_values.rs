use drawing::DisplayList;
use interface_kit::{View, column};
use reactive_values::Reactive;

use super::{AppNews, WHOLE_AREA};
use crate::shell::{CoveredTopFade, NotebookShell, StripBottomFade};

#[derive(Clone, Copy, Debug)]
pub(super) struct ChromeValues {
    strip_bottom: Reactive<Option<StripBottomFade>>,
    covered_top: Reactive<Option<CoveredTopFade>>,
    focus_ring: Reactive<DisplayList>,
}

impl ChromeValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        Self {
            strip_bottom: Reactive::new("strip bottom fade", shell.strip_bottom_fade()),
            covered_top: Reactive::new("covered top fade", shell.covered_top_fade()),
            focus_ring: Reactive::new("keyboard focus ring", shell.focus_ring()),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.strip_bottom.set(shell.strip_bottom_fade());
        self.covered_top.set(shell.covered_top_fade());
        self.focus_ring.set(shell.focus_ring());
    }

    pub(super) fn focus_ring_view(self) -> View<AppNews> {
        column(Vec::new())
            .named("keyboard focus ring")
            .draw_from(self.focus_ring, |ring, _, display_list| {
                for item in ring.items() {
                    display_list.push(item.clone());
                }
            })
            .style(WHOLE_AREA)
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
