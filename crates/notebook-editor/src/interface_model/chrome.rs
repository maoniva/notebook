use super::{InterfaceModel, OpenSidebars, SidebarArrangement, ToolbarShowing};
use crate::Sidebar;

/// Whether typing or Escape hid the chrome, whether it rests after a scroll, and which sidebars show in full.
///
/// The chrome is the sidebars, with their headers, the two buttons that open them, and the window chrome.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChromeShowing {
    hidden: bool,
    resting: bool,
    in_full: OpenSidebars,
}

/// A part of the chrome that fades as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChromeRegion {
    /// A sidebar, with its header.
    Sidebar(Sidebar),
    /// The button that opens and closes a sidebar.
    SidebarButton(Sidebar),
    /// The window's own buttons over the app area, as a group, which the platform draws.
    WindowButtons,
    /// The window's bright edge, which the platform draws and which shows where the window's own buttons do.
    WindowEdge,
}

/// Whether a chrome region shows in the app area, and whether the pointer is over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChromeRegionSight {
    /// It does not show, as a closed sidebar, or the window chrome in full screen.
    Unseen,
    /// It shows, with the pointer elsewhere.
    Seen,
    /// It shows, with the pointer over it.
    UnderPointer,
}

/// How much of a chrome region shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChromeLevel {
    /// Not drawn.
    Hidden,
    /// Drawn faint, at 0.3.
    Resting,
    /// Drawn whole.
    Full,
}

impl ChromeShowing {
    /// The chrome as it shows at a launch with `open` open: each open sidebar in full.
    #[must_use]
    pub const fn with_open(open: OpenSidebars) -> Self {
        Self {
            hidden: false,
            resting: false,
            in_full: open,
        }
    }

    /// Whether typing or Escape hid it.
    #[must_use]
    pub const fn is_hidden(self) -> bool {
        self.hidden
    }

    /// Whether it rests after a scroll.
    #[must_use]
    pub const fn is_resting(self) -> bool {
        self.resting
    }

    /// Whether the sidebar shows in full whatever else holds.
    #[must_use]
    pub const fn shows_in_full(self, sidebar: Sidebar) -> bool {
        match sidebar {
            Sidebar::Notes => self.in_full.notes,
            Sidebar::Info => self.in_full.info,
        }
    }

    /// The level `region` is drawn at. The window chrome is full where the app area does not show it, since the
    /// platform then shows it only when the person reaches for it. The window's edge never rests.
    #[must_use]
    pub const fn level(self, region: ChromeRegion, sight: ChromeRegionSight) -> ChromeLevel {
        if matches!(
            region,
            ChromeRegion::WindowButtons | ChromeRegion::WindowEdge
        ) && matches!(sight, ChromeRegionSight::Unseen)
        {
            return ChromeLevel::Full;
        }
        if let ChromeRegion::Sidebar(sidebar) = region
            && self.shows_in_full(sidebar)
        {
            return ChromeLevel::Full;
        }
        if self.hidden {
            ChromeLevel::Hidden
        } else if matches!(region, ChromeRegion::WindowEdge) {
            ChromeLevel::Full
        } else if self.resting {
            ChromeLevel::Resting
        } else if matches!(sight, ChromeRegionSight::UnderPointer) {
            ChromeLevel::Full
        } else {
            ChromeLevel::Resting
        }
    }

    pub(super) const fn keep_in_full(&mut self, sidebar: Sidebar) {
        match sidebar {
            Sidebar::Notes => self.in_full.notes = true,
            Sidebar::Info => self.in_full.info = true,
        }
    }

    const fn hide(&mut self) {
        *self = Self {
            hidden: true,
            resting: false,
            in_full: OpenSidebars {
                notes: false,
                info: false,
            },
        };
    }
}

impl InterfaceModel {
    /// The chrome: whether typing or Escape hid it, whether it rests after a scroll, and which sidebars show in full.
    #[must_use]
    pub const fn chrome(&self) -> ChromeShowing {
        self.chrome
    }

    pub(super) const fn hide_chrome_for_typing(&mut self, action: &super::Action) {
        if !self.settings_pane_open()
            && matches!(
                action,
                super::Action::Type { .. } | super::Action::Compose { .. }
            )
        {
            self.chrome.hide();
        }
    }

    pub(super) const fn apply_chrome_action(&mut self, action: &super::Action) -> bool {
        match *action {
            super::Action::ShowChrome => self.show_chrome(),
            super::Action::RestChrome => self.rest_chrome(),
            super::Action::KeepSidebarInFull(sidebar) => self.keep_sidebar_in_full(sidebar),
            super::Action::SettleSidebars(open) => self.settle_sidebars(open),
            _ => false,
        }
    }

    const fn show_chrome(&mut self) -> bool {
        self.chrome.hidden = false;
        self.chrome.resting = false;
        true
    }

    pub(super) const fn bring_back_hidden_chrome(&mut self) {
        self.chrome.hidden = false;
    }

    const fn rest_chrome(&mut self) -> bool {
        self.chrome.hidden = false;
        self.chrome.resting = true;
        true
    }

    const fn keep_sidebar_in_full(&mut self, sidebar: Sidebar) -> bool {
        self.chrome.keep_in_full(sidebar);
        true
    }

    pub(super) const fn toggle_sidebar(&mut self, sidebar: Sidebar) {
        let toggled = self.open_sidebars.toggled(sidebar);
        let open = match self.sidebar_arrangement {
            SidebarArrangement::Strip => toggled.only(sidebar),
            SidebarArrangement::Beside => {
                let is_open = match sidebar {
                    Sidebar::Notes => self.open_sidebars.notes,
                    Sidebar::Info => self.open_sidebars.info,
                };
                if is_open && !self.chrome.shows_in_full(sidebar) {
                    self.open_sidebars
                } else {
                    toggled
                }
            }
        };
        let _ = self.set_open_sidebars(open);
        self.chrome.keep_in_full(sidebar);
    }

    const fn settle_sidebars(&mut self, open: OpenSidebars) -> bool {
        if open.notes && !self.open_sidebars.notes {
            self.chrome.keep_in_full(Sidebar::Notes);
        }
        if open.info && !self.open_sidebars.info {
            self.chrome.keep_in_full(Sidebar::Info);
        }
        self.set_open_sidebars(open)
    }

    pub(super) const fn cancel_with_sidebars(&mut self) -> Option<bool> {
        let open = self.open_sidebars;
        if matches!(self.sidebar_arrangement, SidebarArrangement::Strip)
            || (!open.notes && !open.info)
        {
            return None;
        }
        let any_in_full =
            (open.notes && self.chrome.in_full.notes) || (open.info && self.chrome.in_full.info);
        if self.chrome.hidden && !any_in_full {
            self.chrome.in_full = open;
        } else {
            self.chrome.hide();
            self.toolbar = ToolbarShowing::Hidden;
        }
        Some(true)
    }
}
