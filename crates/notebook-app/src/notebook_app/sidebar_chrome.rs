use drawing::{Colour, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::HitKind;
use interface_kit::{
    ControlState, ControlStates, DrawContext, GroupNumbers, HeaderButtonLook, Length, Placing,
    Role, SidePanelsPlace, SidebarButtonDrawing, SidebarPanelDrawing, Style, View, column,
    presses_button,
};
use notebook_editor::{ChromeRegion, Sidebar};
use reactive_values::{Derived, Reactive, Readable, derived};

use super::{AppNews, WHOLE_AREA};
use crate::shell::{ControlUsedByKey, NotebookShell, side_of};

#[derive(Clone, Copy, Debug)]
pub(super) struct FadedChrome<T: 'static> {
    region: ChromeRegion,
    drawn: Derived<Option<T>>,
    drawn_name: &'static str,
    opacity: Reactive<u8>,
}

impl<T: Copy + PartialEq + Send + 'static> FadedChrome<T> {
    fn of(
        shell: &NotebookShell,
        region: ChromeRegion,
        names: ChromeNames,
        drawn: impl Fn() -> Option<T> + 'static,
    ) -> Self {
        Self {
            region,
            drawn: derived(names.drawn, drawn),
            drawn_name: names.drawn,
            opacity: Reactive::new(names.opacity, shell.chrome_region_opacity(region)),
        }
    }

    fn stamp(self, shell: &NotebookShell) {
        self.opacity.set(shell.chrome_region_opacity(self.region));
    }

    fn runs_of(self, name: &str) -> Option<u64> {
        (name == self.drawn_name).then(|| self.drawn.runs())
    }

    fn faded(self, view: View<AppNews>) -> View<AppNews> {
        view.group_numbers_from(self.opacity, |opacity| GroupNumbers {
            opacity: *opacity,
            ..GroupNumbers::NONE
        })
    }
}

impl FadedChrome<SidebarPanelDrawing> {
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
    chrome: FadedChrome<SidebarButtonDrawing>,
    open: Reactive<bool>,
}

impl SidebarButtonValues {
    fn of(shell: &NotebookShell, sidebar: Sidebar, panels: SidePanelsDrawn) -> Self {
        let names = sidebar_button_names(sidebar);
        Self {
            sidebar,
            chrome: FadedChrome::of(
                shell,
                ChromeRegion::SidebarButton(sidebar),
                names.chrome,
                move || panels.button_of(sidebar),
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
    drawn: Option<&SidebarButtonDrawing>,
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

#[derive(Clone, Copy, Debug)]
pub(super) struct SidePanelsDrawn {
    pub(super) sidebars_beside: Reactive<bool>,
    pub(super) place: SidePanelsPlace,
    pub(super) paper: Derived<Option<Colour>>,
}

impl SidePanelsDrawn {
    fn panel_of(self, sidebar: Sidebar) -> Option<SidebarPanelDrawing> {
        self.place_beside()
            .zip(self.paper.get())
            .map(|(place, paper)| place.panel_drawing(side_of(sidebar), paper))
    }

    fn button_of(self, sidebar: Sidebar) -> Option<SidebarButtonDrawing> {
        self.place_beside()
            .map(|place| place.button_drawing(side_of(sidebar)))
    }

    fn place_beside(self) -> Option<SidePanelsPlace> {
        self.sidebars_beside.get().then_some(self.place)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SidebarChromeValues {
    pub(super) notes_panel: FadedChrome<SidebarPanelDrawing>,
    pub(super) info_panel: FadedChrome<SidebarPanelDrawing>,
    pub(super) notes_button: SidebarButtonValues,
    pub(super) info_button: SidebarButtonValues,
}

impl SidebarChromeValues {
    pub(super) fn of(shell: &NotebookShell, panels: SidePanelsDrawn) -> Self {
        let panel = |sidebar, names| {
            FadedChrome::of(shell, ChromeRegion::Sidebar(sidebar), names, move || {
                panels.panel_of(sidebar)
            })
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
            notes_button: SidebarButtonValues::of(shell, Sidebar::Notes, panels),
            info_button: SidebarButtonValues::of(shell, Sidebar::Info, panels),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.notes_panel.stamp(shell);
        self.info_panel.stamp(shell);
        self.notes_button.stamp(shell);
        self.info_button.stamp(shell);
    }

    pub(super) fn runs_of(self, name: &str) -> Option<u64> {
        self.notes_panel
            .runs_of(name)
            .or_else(|| self.info_panel.runs_of(name))
            .or_else(|| self.notes_button.chrome.runs_of(name))
            .or_else(|| self.info_button.chrome.runs_of(name))
    }
}
