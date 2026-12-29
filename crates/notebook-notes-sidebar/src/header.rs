use crate::theme::{
    HEADER_BUTTON_GAP_TO_EDGE, STRIP_HEADER_BUTTON_BELOW_COVERED_TOP, STRIP_HEADER_BUTTON_PICTURE,
    STRIP_HEADER_BUTTON_SIDE, STRIP_HEADER_SIDE_ROOM, STRIP_ROWS_BELOW_HEADER_BUTTON,
};
use drawing::Colour;
use geometry::{Point, Rect, Size};
use interface_kit::{
    ControlId, HeaderBand, MenuContent, MenuFrom, MenuItem, MenuOpenedBy, MenuShown, Picture,
    PictureStep, ShownHeaderButton, Theme,
};
use notebook_editor::NoteListShows;
use notebook_model::NoteOrder;

use crate::note_list::RECENTLY_DELETED;
use crate::sidebar_menus::{NotesSidebarMenu, NotesSidebarMenuItem, NotesSidebarMenuOpener};

use crate::{NotesSidebarControls, NotesSidebarLook};

/// The note list filter button's id, which its view is named after.
pub const NOTE_LIST_FILTER_BUTTON: ControlId = ControlId::new("notes sidebar note list filter", 0);

const NOTE_LIST_FILTER_MENU: ControlId = ControlId::new("note list filter menu", 0);
pub const NOTE_LIST_FILTER_LABEL: &str = "Note List Filter";
const NOTE_ORDERS: [(NoteOrder, &str); 3] = [
    (NoteOrder::Written, "Written"),
    (NoteOrder::Created, "Created"),
    (NoteOrder::Modified, "Edited"),
];

const LINES_GETTING_SHORTER: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(4.0, 7.0),
        PictureStep::LineTo(20.0, 7.0),
        PictureStep::MoveTo(7.0, 12.0),
        PictureStep::LineTo(17.0, 12.0),
        PictureStep::MoveTo(10.0, 17.0),
        PictureStep::LineTo(14.0, 17.0),
    ],
};

/// Where the notes sidebar's header lies: the sidebar's content at its whole width, the part of it that shows, and
/// the top of the button that opens the sidebar, which the header's button lines up with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotesSidebarHeaderPlace {
    /// Where the sidebar's content is laid out.
    pub content: Rect,
    /// The part of the app area the sidebar covers now.
    pub shown: Rect,
    /// Where paper lies behind the button that opens the sidebar, in the sidebar's coordinates, whose top the header's
    /// button lines up with.
    pub paper_behind_sidebar_button: Rect,
    /// The paper the sidebar is filled with.
    pub paper: Colour,
}

/// What the note list filter menu offers: the note orders and Recently Deleted, each ticked while it is in use, and
/// Delete All… while the note list shows Recently Deleted and it holds any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteListFilterMenuOffers {
    /// The note order, which the menu ticks.
    pub current: NoteOrder,
    /// What the note list shows.
    pub shows: NoteListShows,
    /// Whether Recently Deleted holds any note, without which Delete All… is not offered.
    pub any_deleted: bool,
}

/// The room on a phone's strip from the sidebar's top to the first row, which clears the header's button below the
/// `covered_top` the platform covers.
pub fn strip_room_above_rows(covered_top: f32) -> f32 {
    covered_top
        + STRIP_HEADER_BUTTON_BELOW_COVERED_TOP
        + STRIP_HEADER_BUTTON_SIDE
        + STRIP_ROWS_BELOW_HEADER_BUTTON
}

/// How far below the sidebar's top the middle of the header's button lies on a phone's strip that keeps
/// `room_above_rows` clear, which [`strip_room_above_rows`] gives.
pub fn strip_header_button_middle(room_above_rows: f32) -> f32 {
    room_above_rows - STRIP_ROWS_BELOW_HEADER_BUTTON - STRIP_HEADER_BUTTON_SIDE / 2.0
}

/// How far the header's button starts from the leading side of a phone's strip `content_width` wide.
pub fn strip_header_button_left(content_width: f32) -> f32 {
    content_width - STRIP_HEADER_SIDE_ROOM - STRIP_HEADER_BUTTON_SIDE
}

/// The top of the notes sidebar: the place its view draws the note list filter button at, and the button's menu.
///
/// The button is level with the button that opens the sidebar, and slides with the sidebar. It opens a menu of the
/// three note orders and Recently Deleted, with a tick at each in use.
#[derive(Clone, Debug, PartialEq)]
pub struct NotesSidebarHeader {
    note_list_filter: Option<ShownHeaderButton>,
    theme: Theme,
    button_in_circle: bool,
    band: Option<HeaderBand>,
}

impl NotesSidebarHeader {
    /// A header in `theme`, not placed.
    #[must_use]
    pub const fn new(theme: Theme) -> Self {
        Self {
            note_list_filter: None,
            theme,
            button_in_circle: false,
            band: None,
        }
    }

    /// Draws its button in `theme` from now on, laid out as before: a theme of another appearance, with the same
    /// sizes.
    pub const fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Puts it in the notes sidebar where `place` says.
    pub fn place(&mut self, place: NotesSidebarHeaderPlace) {
        self.button_in_circle = false;
        let content = place.content;
        let width = f32::from(self.theme.sizes.sidebar_button_width);
        let left = content.origin.x + content.size.width - HEADER_BUTTON_GAP_TO_EDGE - width;
        let button = shown_button(
            Point::new(left, place.paper_behind_sidebar_button.origin.y),
            place.shown,
            LINES_GETTING_SHORTER,
            &self.theme,
        );
        self.note_list_filter = Some(button);
        self.band = Some(HeaderBand::new(
            &self.theme.sizes,
            place.paper,
            place.paper_behind_sidebar_button,
            Some(button.place),
        ));
    }

    /// Puts its button where a phone's strip shows it: a circle 44 across at the trailing end of `content`, below the
    /// `covered_top` the platform covers.
    pub fn place_on_strip(&mut self, content: Rect, shown: Rect, covered_top: f32) {
        let side = STRIP_HEADER_BUTTON_SIDE;
        self.note_list_filter = Some(shown_button(
            Point::new(
                content.origin.x + strip_header_button_left(content.size.width),
                content.origin.y + covered_top + STRIP_HEADER_BUTTON_BELOW_COVERED_TOP,
            ),
            shown,
            LINES_GETTING_SHORTER,
            &sized(
                &self.theme,
                Size::new(side, side),
                STRIP_HEADER_BUTTON_PICTURE,
            ),
        ));
        self.button_in_circle = true;
        self.band = None;
    }

    /// It stops showing and taking input, as the sidebar closes, which drops its menu with the note list filter button.
    pub const fn hide(&mut self) {
        self.button_in_circle = false;
        self.note_list_filter = None;
        self.band = None;
    }

    /// The note list filter menu below its button, with what `offers` says, as a press on the button or a key opens it,
    /// or nothing while the button is not placed.
    #[must_use]
    pub fn note_list_filter_menu(
        &self,
        offers: NoteListFilterMenuOffers,
        by_key: bool,
    ) -> Option<NotesSidebarMenu> {
        let button = self.note_list_filter.as_ref().and_then(shown_rect)?;
        let shows_deleted = offers.shows == NoteListShows::RecentlyDeleted;
        let mut items: Vec<MenuItem<NotesSidebarMenuItem>> = NOTE_ORDERS
            .into_iter()
            .map(|(order, word)| {
                MenuItem::item(NotesSidebarMenuItem::NoteOrder(order), word)
                    .checked(order == offers.current)
            })
            .collect();
        items.push(MenuItem::Section);
        items.push(
            MenuItem::item(NotesSidebarMenuItem::RecentlyDeleted, RECENTLY_DELETED)
                .checked(shows_deleted),
        );
        if shows_deleted && offers.any_deleted {
            items.push(MenuItem::Section);
            items
                .push(MenuItem::item(NotesSidebarMenuItem::DeleteAll, "Delete All…").destructive());
        }
        Some(NotesSidebarMenu {
            opener: NotesSidebarMenuOpener::NoteListFilter,
            shown: MenuShown {
                content: MenuContent {
                    id: NOTE_LIST_FILTER_MENU,
                    label: NOTE_LIST_FILTER_LABEL.to_owned(),
                    items,
                },
                from: MenuFrom::Control(button),
                opened_by: MenuOpenedBy::key_or_press(by_key),
            },
        })
    }

    /// Whether its note list filter button is placed.
    #[must_use]
    pub const fn shows_note_list_filter(&self) -> bool {
        self.note_list_filter.is_some()
    }

    /// How its button shows, for the sidebar's views, with the notes sidebar controls as `controls` lays them out,
    /// faded to `opacity`, the note list filter menu open or not, and the note list showing what `note_list_shows`
    /// says.
    #[must_use]
    pub const fn look(
        &self,
        opacity: u8,
        controls: Option<NotesSidebarControls>,
        note_list_filter_menu_open: bool,
        note_list_shows: NoteListShows,
    ) -> NotesSidebarLook {
        NotesSidebarLook {
            note_list_filter: self.note_list_filter,
            note_list_filter_in_circle: self.button_in_circle,
            shows_recently_deleted: matches!(note_list_shows, NoteListShows::RecentlyDeleted),
            note_list_filter_menu_open,
            controls,
            opacity,
            header_band: self.band,
            strip_paper: None,
        }
    }
}

fn shown_button(
    top_left: Point,
    shown: Rect,
    picture: Picture,
    theme: &Theme,
) -> ShownHeaderButton {
    let sizes = theme.sizes;
    ShownHeaderButton {
        place: Rect::new(
            top_left,
            Size::new(
                f32::from(sizes.sidebar_button_width),
                f32::from(sizes.sidebar_button_height),
            ),
        ),
        shown,
        picture,
        theme: *theme,
    }
}

pub fn shown_rect(button: &ShownHeaderButton) -> Option<Rect> {
    button.place.overlap(button.shown)
}

fn sized(theme: &Theme, size: Size, picture: u16) -> Theme {
    let whole =
        |length: f32| u16::try_from(geometry::whole_pixels_nearest(f64::from(length))).unwrap_or(0);
    Theme {
        sizes: interface_kit::ControlSizes {
            sidebar_button_width: whole(size.width),
            sidebar_button_height: whole(size.height),
            sidebar_button_picture_size: picture,
            sidebar_button_corner_radius: whole(size.height / 2.0),
            ..theme.sizes
        },
        ..*theme
    }
}
