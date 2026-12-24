use geometry::{Insets, Point, Size};
use host_contract::{AppArea, HostState, PointerKind};

use crate::animation::DragRelease;
use crate::room::covered_insets_with_keyboard;
use crate::side_panels::{SidebarSide, sidebar_button_place};
use crate::theme::{ControlSizes, Theme};
use crate::view_tree::{Alignment, Length, Placing, Style};

const SHEET_CLOSES_PAST_SHARE: f64 = 1.0 / 3.0;
const SHEET_CLOSES_PAST_SPEED: f64 = 600.0;

/// What a panel reads of the host: its theme, and how it lies in the app area.
#[derive(Clone, Copy, PartialEq)]
pub struct PanelHost {
    pub theme: Theme,
    pub arrangement: PanelArrangement,
    app_area_size: Size,
}

/// How a panel lies in the app area.
#[derive(Clone, Copy, PartialEq)]
pub enum PanelArrangement {
    /// At the top right of the room inside `room`, under a mouse or a pen.
    Floating { room: Insets, width: f32 },
    /// Over the whole app area from `top` down, with a finger; what it holds keeps clear of `covered` at its other
    /// edges.
    Sheet {
        top: f32,
        height: f32,
        covered: Insets,
    },
}

impl PanelArrangement {
    fn floating(area: &AppArea, sizes: &ControlSizes) -> Self {
        let covered = covered_insets_with_keyboard(area);
        let edge_room = f32::from(sizes.panel_edge_room);
        let button =
            sidebar_button_place(SidebarSide::Right, area.size, area.window_buttons, sizes);
        let below_button =
            button.origin.y + button.size.height + f32::from(sizes.sidebar_button_gap);
        let room = Insets::new(
            below_button.max(covered.top),
            covered.right + edge_room,
            covered.bottom + edge_room,
            covered.left + edge_room,
        );
        Self::Floating {
            room,
            width: f32::from(sizes.panel_width)
                .min(area.size.width - room.left - room.right)
                .max(0.0),
        }
    }

    fn sheet(area: &AppArea) -> Self {
        let covered = covered_insets_with_keyboard(area);
        Self::Sheet {
            top: covered.top,
            height: (area.size.height - covered.top).max(0.0),
            covered: Insets {
                top: 0.0,
                ..covered
            },
        }
    }
}

impl PanelHost {
    pub const BEFORE_THE_HOST_IS_KNOWN: Self = Self {
        theme: Theme::LIGHT,
        arrangement: PanelArrangement::Floating {
            room: Insets::ZERO,
            width: 0.0,
        },
        app_area_size: Size::new(0.0, 0.0),
    };

    pub fn of(state: &HostState) -> Self {
        let theme = Theme::for_host(state);
        Self {
            theme,
            arrangement: match state.abilities.primary_pointer {
                PointerKind::Finger => PanelArrangement::sheet(&state.area),
                PointerKind::Mouse | PointerKind::Pen => {
                    PanelArrangement::floating(&state.area, &theme.sizes)
                }
            },
            app_area_size: state.area.size,
        }
    }

    pub const fn is_sheet(&self) -> bool {
        matches!(self.arrangement, PanelArrangement::Sheet { .. })
    }

    /// Whether a sheet that a drag of it let go closes: past a third of its height, or on its way down fast enough.
    pub fn sheet_closes_when_let_go(&self, release: DragRelease) -> bool {
        match self.arrangement {
            PanelArrangement::Floating { .. } => false,
            PanelArrangement::Sheet { height, .. } => {
                release.place > f64::from(height) * SHEET_CLOSES_PAST_SHARE
                    || release.speed > SHEET_CLOSES_PAST_SPEED
            }
        }
    }
}

/// The style of a view as tall as the room the panel has, or as its content where the panel is no taller.
pub const FILLING_ITS_ROOM: Style = Style {
    grow: 1.0,
    shrinks_past_content: true,
    ..Style::COLUMN
};

/// The style of the view over the app area that the panel lies in.
pub const fn room_style(host: &PanelHost) -> Style {
    match host.arrangement {
        PanelArrangement::Floating { room, .. } => Style {
            padding: room,
            align_children: Alignment::End,
            ..Style::COLUMN
        },
        PanelArrangement::Sheet { top, .. } => Style {
            padding: Insets::new(top, 0.0, 0.0, 0.0),
            ..Style::COLUMN
        },
    }
}

/// The style of the view under a sheet that spans the app area, so that no press beside the sheet is one outside the
/// panel. Under a floating panel it has no size.
pub const fn behind_sheet_style(host: &PanelHost) -> Style {
    let size = match host.arrangement {
        PanelArrangement::Floating { .. } => Size::new(0.0, 0.0),
        PanelArrangement::Sheet { .. } => host.app_area_size,
    };
    Style {
        placing: Placing::At(Point::new(0.0, 0.0)),
        width: Length::Fixed(size.width),
        height: Length::Fixed(size.height),
        ..Style::COLUMN
    }
}

/// The style of the view that moves a sheet, as large as the panel.
pub const fn moved_style(host: &PanelHost) -> Style {
    match host.arrangement {
        PanelArrangement::Floating { width, .. } => Style {
            width: Length::Fixed(width),
            shrinks_past_content: true,
            ..Style::COLUMN
        },
        PanelArrangement::Sheet { height, .. } => Style {
            height: Length::Fixed(height),
            ..Style::COLUMN
        },
    }
}

/// The style of the view that holds the panel's header, its body and its foot, one below another.
pub const fn panel_parts_style(host: &PanelHost) -> Style {
    Style {
        padding: match host.arrangement {
            PanelArrangement::Floating { .. } => Insets::ZERO,
            PanelArrangement::Sheet { covered, .. } => covered,
        },
        ..FILLING_ITS_ROOM
    }
}

/// The style of the scroll view the panel's body lies in, which takes the room a sheet has left.
pub const fn scrolled_body_style(host: &PanelHost) -> Style {
    Style {
        grow: if host.is_sheet() { 1.0 } else { 0.0 },
        shrinks_past_content: true,
        ..Style::COLUMN
    }
}
