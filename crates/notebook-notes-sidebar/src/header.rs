use crate::theme::{
    HEADER_GAP_BETWEEN_BUTTONS, HEADER_NEW_NOTE_GAP_TO_EDGE, HEADER_NEW_NOTE_PICTURE_ON_STRIP,
    HEADER_NOTE_ORDER_PICTURE_ON_STRIP,
};
use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{HostEvent, HostRequest, HostTime, PointerEvent};
use interface_kit::{
    ControlDescriptions, ControlId, ControlState, HeaderButton, HeaderButtonPlace, Menu,
    MenuContent, MenuFrom, MenuItem, MenuOpened, MenuOpening, Picture, PictureStep, Role, Theme,
};
use notebook_editor::{NamedAction, NoteListShows};
use notebook_model::NoteOrder;
use text_layout::Fonts;

use crate::{NotesSidebarLook, NotesSidebarOnStrip};

const NOTE_ORDER_BUTTON: ControlId = ControlId::new("notes sidebar note order", 0);
const NOTE_ORDER_MENU: ControlId = ControlId::new("note order menu", 0);
const NOTE_ORDER_LABEL: &str = "Note Order";
const NOTE_ORDERS: [(NoteOrder, &str); 3] = [
    (NoteOrder::Written, "Written"),
    (NoteOrder::Created, "Created"),
    (NoteOrder::Modified, "Edited"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoteOrderMenuItem {
    Order(NoteOrder),
    RecentlyDeleted,
    BackToNotes,
    DeleteAll,
}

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

/// What the notes sidebar's header did with an event.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotesSidebarHeaderResponse {
    /// The event was the header's, so nothing under it takes it.
    pub taken: bool,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
    /// The action the event names, such as a new note or a note order chosen in its menu.
    pub action: Option<NamedAction>,
    /// What the event asks of the header's user beside an action.
    pub ask: Option<HeaderAsk>,
}

/// What a press in the notes sidebar's header asks of its user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderAsk {
    /// The note order button was pressed, which opens the note order menu.
    OpenNoteOrderMenu,
    /// Delete All… was chosen in the menu, which asks before every note in Recently Deleted is deleted for good.
    DeleteAll,
}

/// What the note order menu offers: the note orders and Recently Deleted while the note list shows the notebook's
/// notes, and the way back to them and Delete All… while it shows Recently Deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteOrderMenuOffers {
    /// The note order, which the menu checks.
    pub current: NoteOrder,
    /// What the note list shows.
    pub shows: NoteListShows,
    /// Whether Recently Deleted holds any note, without which Delete All… is not offered.
    pub any_deleted: bool,
}

/// The band at the top of the notes sidebar, holding the New Note button and the note order button before it.
///
/// The buttons are level with the button that opens the sidebar, and slide with the sidebar. The note order button
/// opens a menu of the three note orders, with a check mark on the current one.
#[derive(Clone, Debug, PartialEq)]
pub struct NotesSidebarHeader {
    new_note: HeaderButton,
    note_order: HeaderButton,
    menu: Option<Menu<NoteOrderMenuItem>>,
    theme: Theme,
    time: HostTime,
    new_note_circle: Option<Rect>,
}

impl NotesSidebarHeader {
    /// A header in `theme`, not placed.
    #[must_use]
    pub fn new(theme: Theme) -> Self {
        Self {
            new_note: HeaderButton::new(
                ControlId::new("notes sidebar new note", 0),
                "New Note",
                SQUARE_AND_PENCIL,
                theme,
            ),
            note_order: HeaderButton::new(
                NOTE_ORDER_BUTTON,
                NOTE_ORDER_LABEL,
                LINES_GETTING_SHORTER,
                theme,
            ),
            menu: None,
            theme,
            time: HostTime(std::time::Duration::ZERO),
            new_note_circle: None,
        }
    }

    /// Puts it in the notes sidebar where `place` says.
    pub fn place(&mut self, place: NotesSidebarHeaderPlace) {
        self.new_note.set_theme(self.theme);
        self.note_order.set_theme(self.theme);
        self.new_note_circle = None;
        let content = place.content;
        let width = f32::from(self.theme.sizes.sidebar_button_width);
        let new_note_left =
            content.origin.x + content.size.width - HEADER_NEW_NOTE_GAP_TO_EDGE - width;
        self.new_note.place(HeaderButtonPlace {
            top_left: Point::new(new_note_left, place.buttons_top),
            shown: place.shown,
        });
        self.note_order.place(HeaderButtonPlace {
            top_left: Point::new(
                new_note_left - HEADER_GAP_BETWEEN_BUTTONS - width,
                place.buttons_top,
            ),
            shown: place.shown,
        });
    }

    /// Puts its buttons where a phone's strip shows them, as the Swift app's iPhone sidebar did: the note order button,
    /// 44 square, at the trailing end of the notebook's title, and New Note as a circle 46 across at the trailing end
    /// of the foot, beside the search field, where `room` places them while the note list has scrolled `scrolled`.
    pub fn place_on_strip(&mut self, room: NotesSidebarOnStrip, shown: Rect, scrolled: f64) {
        let note_order = room.note_order(crate::title_scale(scrolled));
        let new_note = room.new_note();
        self.note_order.set_theme(sized(
            &self.theme,
            note_order.size,
            HEADER_NOTE_ORDER_PICTURE_ON_STRIP,
        ));
        self.new_note.set_theme(sized(
            &self.theme,
            new_note.size,
            HEADER_NEW_NOTE_PICTURE_ON_STRIP,
        ));
        self.note_order.place(HeaderButtonPlace {
            top_left: note_order.origin,
            shown,
        });
        self.new_note.place(HeaderButtonPlace {
            top_left: new_note.origin,
            shown,
        });
        self.new_note_circle = Some(new_note);
    }

    /// It stops showing and taking input, and closes its menu at `time`, as the sidebar closes.
    pub fn hide(&mut self, time: HostTime) {
        self.new_note_circle = None;
        self.new_note.hide();
        self.note_order.hide();
        self.close_menu(time);
    }

    /// Takes the pointer events that are its own, and names the action a press on a button makes.
    pub fn handle_pointer(&mut self, event: &PointerEvent) -> NotesSidebarHeaderResponse {
        let new_note = self.new_note.handle_pointer(event);
        let note_order = self.note_order.handle_pointer(event);
        NotesSidebarHeaderResponse {
            taken: new_note.taken || note_order.taken,
            redraw: new_note.redraw || note_order.redraw,
            action: new_note.pressed.then_some(NamedAction::NewNote),
            ask: note_order.pressed.then_some(HeaderAsk::OpenNoteOrderMenu),
        }
    }

    /// Opens the note order menu below the note order button, with what `offers` says, staying inside `within`, as a
    /// press on the button or a key does.
    pub fn open_note_order_menu(
        &mut self,
        (offers, within): (NoteOrderMenuOffers, Rect),
        MenuOpened { by_key, time }: MenuOpened,
        fonts: &mut Fonts,
    ) {
        self.time = self.time.max(time);
        let Some(button) = self.note_order.shown_rect() else {
            return;
        };
        let items = match offers.shows {
            NoteListShows::Notes => {
                let mut items: Vec<MenuItem<NoteOrderMenuItem>> = NOTE_ORDERS
                    .into_iter()
                    .map(|(order, word)| {
                        MenuItem::item(NoteOrderMenuItem::Order(order), word)
                            .checked(order == offers.current)
                    })
                    .collect();
                items.push(MenuItem::Section);
                items.push(MenuItem::item(
                    NoteOrderMenuItem::RecentlyDeleted,
                    "Recently Deleted",
                ));
                items
            }
            NoteListShows::RecentlyDeleted => {
                let mut items = vec![MenuItem::item(
                    NoteOrderMenuItem::BackToNotes,
                    "Back to Notes",
                )];
                if offers.any_deleted {
                    items.push(MenuItem::Section);
                    items.push(
                        MenuItem::item(NoteOrderMenuItem::DeleteAll, "Delete All…").destructive(),
                    );
                }
                items
            }
        };
        self.menu = Some(Menu::open(
            MenuContent {
                id: NOTE_ORDER_MENU,
                label: NOTE_ORDER_LABEL.to_owned(),
                items,
            },
            MenuOpening {
                from: MenuFrom::Control(button),
                within,
                by_key,
                time,
            },
            self.theme,
            fonts,
        ));
    }

    /// Takes an event while its menu is open, which is offered every event first, and turns a choice into the action
    /// that sets that note order.
    pub fn menu_takes_event(&mut self, event: &HostEvent) -> Option<NotesSidebarHeaderResponse> {
        self.time = self.time.max(event.time);
        let menu = self.menu.as_mut().filter(|menu| menu.is_open())?;
        let response = menu.handle_event(event);
        let action = response.chosen.and_then(|item| match item {
            NoteOrderMenuItem::Order(order) => Some(NamedAction::SetNoteOrder(order)),
            NoteOrderMenuItem::RecentlyDeleted => Some(NamedAction::ShowRecentlyDeleted),
            NoteOrderMenuItem::BackToNotes => Some(NamedAction::ShowNotes),
            NoteOrderMenuItem::DeleteAll => None,
        });
        Some(NotesSidebarHeaderResponse {
            taken: response.taken,
            redraw: response.redraw,
            action,
            ask: (response.chosen == Some(NoteOrderMenuItem::DeleteAll))
                .then_some(HeaderAsk::DeleteAll),
        })
    }

    /// Whether its menu is open.
    #[must_use]
    pub fn menu_is_open(&self) -> bool {
        self.menu.as_ref().is_some_and(Menu::is_open)
    }

    /// Closes its menu at `time`.
    pub fn close_menu(&mut self, time: HostTime) {
        if let Some(menu) = self.menu.as_mut() {
            menu.close(time);
        }
    }

    /// Moves its menu on to `time`, and lets go of a menu that has gone.
    pub fn advance(&mut self, time: HostTime) {
        self.time = time;
        if let Some(menu) = self.menu.as_mut() {
            menu.advance(time);
            if menu.is_gone(time) {
                self.menu = None;
            }
        }
    }

    /// What its menu asks of the host, as it was last moved on.
    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        if let Some(menu) = self.menu.as_mut() {
            menu.drain_requests(self.time, requests);
        }
    }

    /// Whether `point` lies on its open menu.
    #[must_use]
    pub fn menu_contains(&self, point: Point) -> bool {
        self.menu.as_ref().is_some_and(|menu| menu.contains(point))
    }

    /// How its buttons show, for the sidebar's views, faded to `opacity`.
    #[must_use]
    pub fn look(&self, opacity: u8) -> NotesSidebarLook {
        NotesSidebarLook {
            note_order: self.note_order.shown(),
            new_note: self.new_note.shown(),
            new_note_circle: self
                .new_note_circle
                .filter(|_| self.new_note.shown_rect().is_some()),
            opacity,
        }
    }

    /// Adds its open menu to a display list as it looks at `time`, over everything else.
    pub fn draw_menu(&self, time: HostTime, display_list: &mut DisplayList) {
        if let Some(menu) = self.menu.as_ref() {
            menu.draw(time, display_list);
        }
    }

    /// Adds its buttons inside `parent`, the notes sidebar: the note order button as a menu button, expanded while
    /// its menu is open, with the menu inside it, then the New Note button.
    pub fn describe(&self, parent: ControlId, descriptions: &mut ControlDescriptions) {
        if let Some(mut description) = self.note_order.describe(Some(parent)) {
            description.role = Role::MenuButton;
            description.states = description
                .states
                .with_if(ControlState::Expanded, self.menu_is_open());
            descriptions.push(description);
            if let Some(menu) = self.menu.as_ref() {
                menu.describe(Some(NOTE_ORDER_BUTTON), descriptions);
            }
        }
        if let Some(description) = self.new_note.describe(Some(parent)) {
            descriptions.push(description);
        }
    }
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
