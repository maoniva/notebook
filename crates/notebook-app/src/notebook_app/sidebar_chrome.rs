use drawing::DisplayList;
use geometry::Size;
use interface_kit::{DrawnSidebarButton, DrawnSidebarPanel, GroupNumbers, View, column};
use notebook_editor::{ChromeRegion, Sidebar};
use reactive_values::Reactive;

use super::{AppNews, WHOLE_AREA};
use crate::shell::NotebookShell;

pub(super) trait DrawnChrome: Copy + PartialEq + Send + 'static {
    fn draw_over(&self, size: Size, display_list: &mut DisplayList);
}

impl DrawnChrome for DrawnSidebarPanel {
    fn draw_over(&self, size: Size, display_list: &mut DisplayList) {
        self.draw(size, display_list);
    }
}

impl DrawnChrome for DrawnSidebarButton {
    fn draw_over(&self, _: Size, display_list: &mut DisplayList) {
        self.draw(display_list);
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct FadedChrome<T: 'static> {
    region: ChromeRegion,
    drawn_of_sidebar: fn(&NotebookShell, Sidebar) -> Option<T>,
    drawn: Reactive<Option<T>>,
    opacity: Reactive<u8>,
}

pub(super) struct ChromeNames {
    drawn: &'static str,
    opacity: &'static str,
}

impl<T: DrawnChrome> FadedChrome<T> {
    fn of(
        shell: &NotebookShell,
        region: ChromeRegion,
        names: &ChromeNames,
        drawn_of_sidebar: fn(&NotebookShell, Sidebar) -> Option<T>,
    ) -> Self {
        Self {
            region,
            drawn_of_sidebar,
            drawn: Reactive::new(names.drawn, drawn_of_sidebar(shell, sidebar_of(region))),
            opacity: Reactive::new(names.opacity, shell.chrome_region_opacity(region)),
        }
    }

    fn stamp(self, shell: &NotebookShell) {
        self.drawn
            .set((self.drawn_of_sidebar)(shell, sidebar_of(self.region)));
        self.opacity.set(shell.chrome_region_opacity(self.region));
    }

    pub(super) fn view(self, name: &'static str) -> View<AppNews> {
        column(Vec::new())
            .named(name)
            .draw_from(self.drawn, |drawn, context, display_list| {
                if let Some(drawn) = drawn {
                    drawn.draw_over(context.size(), display_list);
                }
            })
            .group_numbers_from(self.opacity, |opacity| GroupNumbers {
                opacity: *opacity,
                ..GroupNumbers::NONE
            })
            .style(WHOLE_AREA)
    }
}

const fn sidebar_of(region: ChromeRegion) -> Sidebar {
    match region {
        ChromeRegion::Sidebar(sidebar) | ChromeRegion::SidebarButton(sidebar) => sidebar,
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SidebarChromeValues {
    pub(super) notes_panel: FadedChrome<DrawnSidebarPanel>,
    pub(super) info_panel: FadedChrome<DrawnSidebarPanel>,
    pub(super) notes_button: FadedChrome<DrawnSidebarButton>,
    pub(super) info_button: FadedChrome<DrawnSidebarButton>,
}

impl SidebarChromeValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        Self {
            notes_panel: FadedChrome::of(
                shell,
                ChromeRegion::Sidebar(Sidebar::Notes),
                &ChromeNames {
                    drawn: "notes sidebar panel drawn",
                    opacity: "notes sidebar panel opacity",
                },
                NotebookShell::side_panel_drawn,
            ),
            info_panel: FadedChrome::of(
                shell,
                ChromeRegion::Sidebar(Sidebar::Info),
                &ChromeNames {
                    drawn: "info sidebar panel drawn",
                    opacity: "info sidebar panel opacity",
                },
                NotebookShell::side_panel_drawn,
            ),
            notes_button: FadedChrome::of(
                shell,
                ChromeRegion::SidebarButton(Sidebar::Notes),
                &ChromeNames {
                    drawn: "notes sidebar button drawn",
                    opacity: "notes sidebar button opacity",
                },
                NotebookShell::sidebar_button_drawn,
            ),
            info_button: FadedChrome::of(
                shell,
                ChromeRegion::SidebarButton(Sidebar::Info),
                &ChromeNames {
                    drawn: "info sidebar button drawn",
                    opacity: "info sidebar button opacity",
                },
                NotebookShell::sidebar_button_drawn,
            ),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.notes_panel.stamp(shell);
        self.info_panel.stamp(shell);
        self.notes_button.stamp(shell);
        self.info_button.stamp(shell);
    }
}
