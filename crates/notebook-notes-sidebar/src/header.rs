use crate::theme::{
    HEADER_GAP_BETWEEN_BUTTONS, HEADER_NEW_NOTE_GAP_TO_EDGE, HEADER_NEW_NOTE_PICTURE_ON_STRIP,
    STRIP_HEADER_BUTTON_PICTURE,
};
use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use interface_kit::{
    ControlId, MenuContent, MenuFrom, MenuItem, MenuOpenedBy, MenuShown, Picture, PictureStep,
    ShownHeaderButton, Theme,
};
use notebook_editor::NoteListShows;
use notebook_model::NoteOrder;

use crate::sidebar_menus::{NotesSidebarMenu, NotesSidebarMenuItem, NotesSidebarMenuOpener};

use crate::{NotesSidebarLook, NotesSidebarOnStrip, SearchFieldPlace};

/// The note list filter button's id, which its view is named after.
pub const NOTE_LIST_FILTER_BUTTON: ControlId = ControlId::new("notes sidebar note list filter", 0);

/// The New Note button's id, which its view is named after.
pub const NEW_NOTE_BUTTON: ControlId = ControlId::new("notes sidebar new note", 0);
/// The Appearance button's id, which its view is named after.
pub const APPEARANCE_BUTTON: ControlId = ControlId::new("notes sidebar appearance", 0);
const NOTE_LIST_FILTER_MENU: ControlId = ControlId::new("note list filter menu", 0);
pub const NOTE_LIST_FILTER_LABEL: &str = "Note List Filter";
pub const NEW_NOTE_LABEL: &str = "New Note";
pub const APPEARANCE_LABEL: &str = "Appearance";
const NOTE_ORDERS: [(NoteOrder, &str); 3] = [
    (NoteOrder::Written, "Written"),
    (NoteOrder::Created, "Created"),
    (NoteOrder::Modified, "Edited"),
];

const SQUARE_AND_PENCIL: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(12.0, 4.0),
        PictureStep::LineTo(4.0, 4.0),
        PictureStep::LineTo(4.0, 20.0),
        PictureStep::LineTo(20.0, 20.0),
        PictureStep::LineTo(20.0, 12.0),
        PictureStep::MoveTo(9.0, 15.0),
        PictureStep::LineTo(10.0, 11.0),
        PictureStep::LineTo(18.5, 2.5),
        PictureStep::LineTo(21.5, 5.5),
        PictureStep::LineTo(13.0, 14.0),
        PictureStep::LineTo(9.0, 15.0),
    ],
};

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

const TWO_SLIDERS: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(4.0, 8.0),
        PictureStep::LineTo(20.0, 8.0),
        PictureStep::MoveTo(15.0, 5.0),
        PictureStep::LineTo(15.0, 11.0),
        PictureStep::MoveTo(4.0, 16.0),
        PictureStep::LineTo(20.0, 16.0),
        PictureStep::MoveTo(9.0, 13.0),
        PictureStep::LineTo(9.0, 19.0),
    ],
};

/// Where the notes sidebar's header lies: the sidebar's content at its whole width, the part of it that shows, and
/// the top of the button that opens the sidebar, which the header's buttons line up with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotesSidebarHeaderPlace {
    /// Where the sidebar's content is laid out.
    pub content: Rect,
    /// The part of the app area the sidebar covers now.
    pub shown: Rect,
    /// The top of the button that opens the sidebar.
    pub buttons_top: f32,
}

/// What the note list filter menu offers: the note orders and Recently Deleted, each ticked while it is in use, and
/// Delete All… while the note list shows Recently Deleted and it holds any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteListFilterMenuOffers {
    /// The note order, which the menu checks.
    pub current: NoteOrder,
    /// What the note list shows.
    pub shows: NoteListShows,
    /// Whether Recently Deleted holds any note, without which Delete All… is not offered.
    pub any_deleted: bool,
}

/// The band at the top of the notes sidebar: the places its views draw its buttons at, and the note list filter menu.
///
/// It holds the New Note button, the note list filter button before it and, on a phone's strip, the Appearance button
/// before that. The buttons are level with the button that opens the sidebar, and slide with the sidebar. The note list
/// filter button opens a menu of the three note orders and Recently Deleted, with a check mark on each in use.
#[derive(Clone, Debug, PartialEq)]
pub struct NotesSidebarHeader {
    new_note: Option<ShownHeaderButton>,
    note_list_filter: Option<ShownHeaderButton>,
    appearance_button: Option<ShownHeaderButton>,
    theme: Theme,
    new_note_circle: Option<Rect>,
    note_list_filter_circle: Option<Rect>,
}

impl NotesSidebarHeader {
    /// A header in `theme`, not placed.
    #[must_use]
    pub const fn new(theme: Theme) -> Self {
        Self {
            new_note: None,
            note_list_filter: None,
            appearance_button: None,
            theme,
            new_note_circle: None,
            note_list_filter_circle: None,
        }
    }

    /// Draws its buttons in `theme` from now on, laid out as before: a theme of another appearance, with the same
    /// sizes.
    pub const fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Puts it in the notes sidebar where `place` says.
    pub fn place(&mut self, place: NotesSidebarHeaderPlace) {
        self.new_note_circle = None;
        self.note_list_filter_circle = None;
        let content = place.content;
        let width = f32::from(self.theme.sizes.sidebar_button_width);
        let new_note_left =
            content.origin.x + content.size.width - HEADER_NEW_NOTE_GAP_TO_EDGE - width;
        self.new_note = Some(shown_button(
            Point::new(new_note_left, place.buttons_top),
            place.shown,
            SQUARE_AND_PENCIL,
            &self.theme,
        ));
        let note_list_filter_left = new_note_left - HEADER_GAP_BETWEEN_BUTTONS - width;
        self.note_list_filter = Some(shown_button(
            Point::new(note_list_filter_left, place.buttons_top),
            place.shown,
            LINES_GETTING_SHORTER,
            &self.theme,
        ));
        self.appearance_button = None;
    }

    /// Puts its buttons where a phone's strip shows them: the note list filter button as a circle 44 across at the
    /// trailing end of the notebook's title, the Appearance button, as large but with no circle, before it, and New
    /// Note as a circle 46 across at the trailing end of the foot, beside the search field, where `room` places them
    /// while the note list has scrolled `scrolled`.
    pub fn place_on_strip(&mut self, room: NotesSidebarOnStrip, shown: Rect, scrolled: f64) {
        let title_scale = crate::title_scale(scrolled);
        let note_list_filter = room.note_list_filter(title_scale);
        let appearance_button = room.appearance_button(title_scale);
        self.appearance_button = Some(shown_button(
            appearance_button.origin,
            shown,
            TWO_SLIDERS,
            &sized(
                &self.theme,
                appearance_button.size,
                STRIP_HEADER_BUTTON_PICTURE,
            ),
        ));
        let new_note = room.new_note();
        self.note_list_filter = Some(shown_button(
            note_list_filter.origin,
            shown,
            LINES_GETTING_SHORTER,
            &sized(
                &self.theme,
                note_list_filter.size,
                STRIP_HEADER_BUTTON_PICTURE,
            ),
        ));
        self.new_note = Some(shown_button(
            new_note.origin,
            shown,
            SQUARE_AND_PENCIL,
            &sized(&self.theme, new_note.size, HEADER_NEW_NOTE_PICTURE_ON_STRIP),
        ));
        self.new_note_circle = Some(new_note);
        self.note_list_filter_circle = Some(note_list_filter);
    }

    /// It stops showing and taking input, as the sidebar closes, which drops its menu with the note list filter button.
    pub const fn hide(&mut self) {
        self.new_note_circle = None;
        self.note_list_filter_circle = None;
        self.new_note = None;
        self.note_list_filter = None;
        self.appearance_button = None;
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
            MenuItem::item(NotesSidebarMenuItem::RecentlyDeleted, "Recently Deleted")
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

    /// How its buttons show, for the sidebar's views, with the search field at `search_field`, faded to `opacity`,
    /// the note list filter menu open or not.
    #[must_use]
    pub fn look(
        &self,
        opacity: u8,
        search_field: Option<SearchFieldPlace>,
        note_list_filter_menu_open: bool,
    ) -> NotesSidebarLook {
        NotesSidebarLook {
            appearance_button: self.appearance_button,
            note_list_filter: self.note_list_filter,
            new_note: self.new_note,
            new_note_circle: self
                .new_note_circle
                .filter(|_| self.new_note.as_ref().and_then(shown_rect).is_some()),
            note_list_filter_circle: self.note_list_filter_circle.filter(|_| {
                self.note_list_filter
                    .as_ref()
                    .and_then(shown_rect)
                    .is_some()
            }),
            shows_recently_deleted: false,
            note_list_filter_menu_open,
            search_field,
            opacity,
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

fn sized(theme: &Theme, size: geometry::Size, picture: u16) -> Theme {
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

pub fn draw_round_control(rect: Rect, theme: &Theme, display_list: &mut DisplayList) {
    let radius = rect.size.height / 2.0;
    display_list.push(drawing::DisplayItem::RoundedRectShadow(
        drawing::RoundedRectShadow {
            rect,
            corner_radius: radius,
            drop: f32::from(theme.sizes.row_shadow_drop),
            blur_deviation: f32::from(theme.sizes.row_shadow_blur_deviation),
            colour: theme.row_shadow,
        },
    ));
    display_list.push(drawing::DisplayItem::FillRoundedRect {
        rect,
        corner_radius: radius,
        colour: theme.row_fill,
    });
}
