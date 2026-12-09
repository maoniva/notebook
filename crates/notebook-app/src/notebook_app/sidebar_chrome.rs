use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{HitKind, HostTime, PointerEvent};
use interface_kit::{
    ControlState, ControlStates, DrawContext, DrawnSidebarButton, DrawnSidebarPanel, GroupNumbers,
    HeaderButtonLook, Length, Placing, Role, Style, View, column, presses_button,
};
use notebook_editor::{ChromeRegion, Sidebar};
use reactive_values::Reactive;

use super::{AppNews, WHOLE_AREA};
use crate::shell::{ControlUsedByKey, NotebookShell};

#[derive(Clone, Copy, Debug)]
pub(super) struct FadedChrome<T: 'static> {
    region: ChromeRegion,
    drawn_of_sidebar: fn(&NotebookShell, Sidebar) -> Option<T>,
    drawn: Reactive<Option<T>>,
    opacity: Reactive<u8>,
}

impl<T: Copy + PartialEq + Send + 'static> FadedChrome<T> {
    fn of(
        shell: &NotebookShell,
        region: ChromeRegion,
        names: ChromeNames,
        drawn_of_sidebar: fn(&NotebookShell, Sidebar) -> Option<T>,
    ) -> Self {
        Self {
            region,
            drawn_of_sidebar,
            drawn: Reactive::new(names.drawn, drawn_of_sidebar(shell, region.sidebar())),
            opacity: Reactive::new(names.opacity, shell.chrome_region_opacity(region)),
        }
    }

    fn stamp(self, shell: &NotebookShell) {
        self.drawn
            .set((self.drawn_of_sidebar)(shell, self.region.sidebar()));
        self.opacity.set(shell.chrome_region_opacity(self.region));
    }

    fn faded(self, view: View<AppNews>) -> View<AppNews> {
        view.group_numbers_from(self.opacity, |opacity| GroupNumbers {
            opacity: *opacity,
            ..GroupNumbers::NONE
        })
    }
}

impl FadedChrome<DrawnSidebarPanel> {
    pub(super) fn view(self, name: &'static str) -> View<AppNews> {
        self.faded(
            column(Vec::new())
                .named(name)
                .draw_from(self.drawn, |drawn, context, display_list| {
                    if let Some(drawn) = drawn {
                        drawn.draw(context.size(), display_list);
                    }
                })
                .style(WHOLE_AREA),
        )
    }
}

#[derive(Clone, Copy, Debug)]
struct ChromeNames {
    drawn: &'static str,
    opacity: &'static str,
}

#[derive(Clone, Copy, Debug)]
struct SidebarButtonNames {
    view: &'static str,
    drawing: &'static str,
    label: &'static str,
    chrome: ChromeNames,
    open: &'static str,
}

const fn sidebar_button_names(sidebar: Sidebar) -> SidebarButtonNames {
    match sidebar {
        Sidebar::Notes => SidebarButtonNames {
            view: "notes sidebar button",
            drawing: "notes sidebar button drawing",
            label: "Show Notes Sidebar",
            chrome: ChromeNames {
                drawn: "notes sidebar button drawn",
                opacity: "notes sidebar button opacity",
            },
            open: "notes sidebar open",
        },
        Sidebar::Info => SidebarButtonNames {
            view: "info sidebar button",
            drawing: "info sidebar button drawing",
            label: "Show Info Sidebar",
            chrome: ChromeNames {
                drawn: "info sidebar button drawn",
                opacity: "info sidebar button opacity",
            },
            open: "info sidebar open",
        },
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SidebarButtonValues {
    sidebar: Sidebar,
    chrome: FadedChrome<DrawnSidebarButton>,
    open: Reactive<bool>,
}

impl SidebarButtonValues {
    fn of(shell: &NotebookShell, sidebar: Sidebar) -> Self {
        let names = sidebar_button_names(sidebar);
        Self {
            sidebar,
            chrome: FadedChrome::of(
                shell,
                ChromeRegion::SidebarButton(sidebar),
                names.chrome,
                NotebookShell::sidebar_button_drawn,
            ),
            open: Reactive::new(names.open, shell.sidebar_open(sidebar)),
        }
    }

    fn stamp(self, shell: &NotebookShell) {
        self.chrome.stamp(shell);
        self.open.set(shell.sidebar_open(self.sidebar));
    }

    pub(super) fn view(self) -> View<AppNews> {
        let names = sidebar_button_names(self.sidebar);
        let drawing = self.chrome.faded(
            column(Vec::new())
                .named(names.drawing)
                .draw_from(self.chrome.drawn, |drawn, context, display_list| {
                    draw_sidebar_button(drawn.as_ref(), context, display_list);
                })
                .on_press(AppNews::SidebarButtonPressed(self.sidebar))
                .style(WHOLE_AREA),
        );
        let view = column(vec![drawing])
            .named(names.view)
            .style_from(self.chrome.drawn, |drawn| {
                placed_at(drawn.map(|drawn| drawn.place))
            })
            .hit_kind(HitKind::Control)
            .on_pointer(super::sidebar_views::desktop_sidebar_pointer)
            .describe(Role::Button, names.label)
            .describe_states_from(self.open, |open| {
                ControlStates::NONE.with_if(ControlState::On, *open)
            });
        let view = match self.sidebar {
            Sidebar::Notes => view.on_keys(
                presses_button,
                AppNews::ControlUsedByKey(ControlUsedByKey::ShowNotesSidebarButton),
            ),
            Sidebar::Info => view,
        };
        view.described_before_siblings()
    }
}

fn draw_sidebar_button(
    drawn: Option<&DrawnSidebarButton>,
    context: &DrawContext,
    display_list: &mut DisplayList,
) {
    let Some(drawn) = drawn else {
        return;
    };
    drawn.draw(HeaderButtonLook::of(context), display_list);
}

fn placed_at(rect: Option<Rect>) -> Style {
    let rect = rect.unwrap_or(Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)));
    Style {
        width: Length::Fixed(rect.size.width),
        height: Length::Fixed(rect.size.height),
        placing: Placing::At(rect.origin),
        ..Style::COLUMN
    }
}

#[derive(Clone, Copy)]
struct SidebarEdgeNames {
    view: &'static str,
    place: &'static str,
    news_of_pointer: fn(PointerEvent, HostTime) -> AppNews,
}

fn sidebar_edge_names(sidebar: Sidebar) -> SidebarEdgeNames {
    match sidebar {
        Sidebar::Notes => SidebarEdgeNames {
            view: "notes sidebar edge",
            place: "notes sidebar edge place",
            news_of_pointer: |pointer, time| {
                AppNews::SidebarEdgePointer(Sidebar::Notes, pointer, time)
            },
        },
        Sidebar::Info => SidebarEdgeNames {
            view: "info sidebar edge",
            place: "info sidebar edge place",
            news_of_pointer: |pointer, time| {
                AppNews::SidebarEdgePointer(Sidebar::Info, pointer, time)
            },
        },
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SidebarEdgeValues {
    sidebar: Sidebar,
    place: Reactive<Option<Rect>>,
}

impl SidebarEdgeValues {
    fn of(shell: &NotebookShell, sidebar: Sidebar) -> Self {
        Self {
            sidebar,
            place: Reactive::new(
                sidebar_edge_names(sidebar).place,
                shell.sidebar_edge_place(sidebar),
            ),
        }
    }

    fn stamp(self, shell: &NotebookShell) {
        self.place.set(shell.sidebar_edge_place(self.sidebar));
    }

    pub(super) fn view(self) -> View<AppNews> {
        let names = sidebar_edge_names(self.sidebar);
        column(Vec::new())
            .named(names.view)
            .style_from(self.place, |place| placed_at(*place))
            .on_pointer(names.news_of_pointer)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SidebarChromeValues {
    pub(super) notes_panel: FadedChrome<DrawnSidebarPanel>,
    pub(super) info_panel: FadedChrome<DrawnSidebarPanel>,
    pub(super) notes_button: SidebarButtonValues,
    pub(super) info_button: SidebarButtonValues,
    pub(super) notes_edge: SidebarEdgeValues,
    pub(super) info_edge: SidebarEdgeValues,
}

impl SidebarChromeValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        let panel = |sidebar, names| {
            FadedChrome::of(
                shell,
                ChromeRegion::Sidebar(sidebar),
                names,
                NotebookShell::side_panel_drawn,
            )
        };
        Self {
            notes_panel: panel(
                Sidebar::Notes,
                ChromeNames {
                    drawn: "notes sidebar panel drawn",
                    opacity: "notes sidebar panel opacity",
                },
            ),
            info_panel: panel(
                Sidebar::Info,
                ChromeNames {
                    drawn: "info sidebar panel drawn",
                    opacity: "info sidebar panel opacity",
                },
            ),
            notes_button: SidebarButtonValues::of(shell, Sidebar::Notes),
            info_button: SidebarButtonValues::of(shell, Sidebar::Info),
            notes_edge: SidebarEdgeValues::of(shell, Sidebar::Notes),
            info_edge: SidebarEdgeValues::of(shell, Sidebar::Info),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.notes_panel.stamp(shell);
        self.info_panel.stamp(shell);
        self.notes_button.stamp(shell);
        self.info_button.stamp(shell);
        self.notes_edge.stamp(shell);
        self.info_edge.stamp(shell);
    }
}
