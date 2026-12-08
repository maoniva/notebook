use drawing::DisplayList;
use geometry::Size;
use interface_kit::{GroupNumbers, PanelFill, View, column};
use notebook_editor::{ChromeRegion, Sidebar};
use reactive_values::Reactive;

use super::{AppNews, WHOLE_AREA};
use crate::shell::{NotebookShell, SidebarButtonDrawn};

pub(super) trait DrawnChrome: Copy + PartialEq + Send + 'static {
    fn draw(&self, size: Size, display_list: &mut DisplayList);
}

impl DrawnChrome for PanelFill {
    fn draw(&self, size: Size, display_list: &mut DisplayList) {
        Self::draw(*self, size, display_list);
    }
}

impl DrawnChrome for SidebarButtonDrawn {
    fn draw(&self, _: Size, display_list: &mut DisplayList) {
        Self::draw(self, display_list);
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct FadedChrome<T: 'static> {
    region: ChromeRegion,
    drawn_of: fn(&NotebookShell, ChromeRegion) -> Option<T>,
    drawn: Reactive<Option<T>>,
    opacity: Reactive<u8>,
}

impl<T: DrawnChrome> FadedChrome<T> {
    pub(super) fn of(
        shell: &NotebookShell,
        region: ChromeRegion,
        drawn_of: fn(&NotebookShell, ChromeRegion) -> Option<T>,
    ) -> Self {
        Self {
            region,
            drawn_of,
            drawn: Reactive::new("sidebar chrome drawn", drawn_of(shell, region)),
            opacity: Reactive::new(
                "sidebar chrome opacity",
                shell.chrome_region_opacity(region),
            ),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.drawn.set((self.drawn_of)(shell, self.region));
        self.opacity.set(shell.chrome_region_opacity(self.region));
    }

    pub(super) fn view(self, name: &'static str) -> View<AppNews> {
        column(Vec::new())
            .named(name)
            .draw_from(self.drawn, |drawn, context, display_list| {
                if let Some(drawn) = drawn {
                    drawn.draw(context.size(), display_list);
                }
            })
            .group_numbers_from(self.opacity, |opacity| GroupNumbers {
                opacity: *opacity,
                ..GroupNumbers::NONE
            })
            .style(WHOLE_AREA)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SidebarChromeValues {
    pub(super) notes_panel: FadedChrome<PanelFill>,
    pub(super) info_panel: FadedChrome<PanelFill>,
    pub(super) notes_button: FadedChrome<SidebarButtonDrawn>,
    pub(super) info_button: FadedChrome<SidebarButtonDrawn>,
}

impl SidebarChromeValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        let panel = |sidebar| {
            FadedChrome::of(
                shell,
                ChromeRegion::Sidebar(sidebar),
                NotebookShell::side_panel_fill,
            )
        };
        let button = |sidebar| {
            FadedChrome::of(
                shell,
                ChromeRegion::SidebarButton(sidebar),
                NotebookShell::sidebar_button_drawn,
            )
        };
        Self {
            notes_panel: panel(Sidebar::Notes),
            info_panel: panel(Sidebar::Info),
            notes_button: button(Sidebar::Notes),
            info_button: button(Sidebar::Info),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.notes_panel.stamp(shell);
        self.info_panel.stamp(shell);
        self.notes_button.stamp(shell);
        self.info_button.stamp(shell);
    }
}
