use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostState, HostTime, ScrollerName, TextInputDocument,
};
use std::collections::BTreeMap;

use interface_kit::{
    ControlDescriptions, ControlId, DescribesControls, List, ListActivation, ListPlace, ListRow,
    Picture, PictureStep, RowAction, RowActionShows, Theme,
};
use text_layout::Fonts;

use crate::calendar_page::CalendarPage;
use crate::dialog_page::DialogPage;
use crate::field_page::FieldPage;
use crate::menu_page::MenuPage;

const PAPER: Colour = Colour::opaque(255, 254, 252);

const CROSS: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(6.0, 6.0),
        PictureStep::LineTo(18.0, 18.0),
        PictureStep::MoveTo(18.0, 6.0),
        PictureStep::LineTo(6.0, 18.0),
    ],
};

const PIN: Picture = Picture {
    steps: &[
        PictureStep::Dot(12.0, 8.0, 4.0),
        PictureStep::MoveTo(12.0, 12.0),
        PictureStep::LineTo(12.0, 21.0),
    ],
};

/// Every how many rows of the list page a row has an action that always shows, beside the one that shows under the
/// mouse.
pub const LIST_PAGE_ROWS_PINNED_EVERY: usize = 5;

/// How many rows the list page's list has.
pub const LIST_PAGE_ROWS: usize = 40;

/// How wide the list page's list is, from the app area's left edge, with a hairline at its right edge.
pub const LIST_PAGE_WIDTH: f32 = 260.0;

/// The room the list page's list keeps clear above its first row and below its last.
pub const LIST_PAGE_ROOM: f32 = 8.0;

/// Which page of controls the test app shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlsPage {
    /// A list labelled "Rows" of [`LIST_PAGE_ROWS`] rows down the app area's left side, [`LIST_PAGE_WIDTH`] wide,
    /// with the keyboard's focus. Row `n`, from 1, reads "Row n" over "Second line n". A press or Return on a row
    /// marks it and reveals it.
    List,
    /// A menu button labelled "Fruit" at the app area's top left, [`crate::MENU_BUTTON`], whose menu, labelled
    /// "Fruit" too, has items with a check mark, a second line, sections, a disabled item, a submenu "Berries" and a
    /// destructive item. A press on the button, or Down, Return or Space, opens it; a second menu button, "Low Fruit",
    /// as large and as far left, [`crate::LOW_MENU_BUTTON_ABOVE_BOTTOM`] above the bottom of the app area, opens the
    /// same items in a menu labelled "Low Fruit"; a secondary press anywhere else opens them at the pointer. A line of
    /// text says "Nothing Chosen", or "Chose" and the item chosen last.
    Menu,
    /// A rounded text field labelled "Name" at [`crate::FIELD_ORIGIN`], [`crate::FIELD_WIDTH`] wide, with the
    /// placeholder "Untitled" and the keyboard's focus, whose text input document is the app's. A line of text says
    /// "Nothing Submitted", "Submitted" and the text when Return was last pressed, or "Cancelled" after Escape. It
    /// cuts, copies and pastes plain text through the host's clipboard.
    Field,
    /// A line of text "Fruit: Apples" and two buttons, "Rename…" at [`crate::RENAME_BUTTON`], which asks for a new
    /// name in a dialog "Rename Fruit" with a text field labelled "Name", and "Throw Away…" at
    /// [`crate::THROW_AWAY_BUTTON`], which asks "Throw Away Apples?" with a destructive button. An empty name, or
    /// "Pears" in any case, is refused with a problem, shown once the name was changed or Return pressed.
    Dialog,
    /// A button labelled "Choose Day" at the app area's top left, [`crate::CALENDAR_BUTTON`], whose press, Return or
    /// Space opens a calendar's panel labelled "Day" below it, with 10 November 2026 chosen and 22 November 2026 as
    /// today, its words in English and its weeks from Sunday. A line beside the button says "Day" and the day set
    /// last.
    Calendar,
}

impl ControlsPage {
    /// The page a script names, such as `list`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "list" => Some(Self::List),
            "menu" => Some(Self::Menu),
            "field" => Some(Self::Field),
            "dialog" => Some(Self::Dialog),
            "calendar" => Some(Self::Calendar),
            _ => None,
        }
    }
}

/// An app that shows one page of the interface kit's controls and holds no Notebook type, so that each control has
/// scripts of its own.
#[derive(Debug)]
pub struct ControlsApp {
    page: ControlsPage,
    fonts: Fonts,
    state: Option<HostState>,
    theme: Theme,
    list: List,
    menu_page: MenuPage,
    field_page: FieldPage,
    dialog_page: DialogPage,
    row_second_lines: BTreeMap<usize, String>,
    calendar_page: CalendarPage,
    requests: Vec<HostRequest>,
}

impl ControlsApp {
    /// The app showing `page`.
    #[must_use]
    pub fn new(page: ControlsPage) -> Self {
        let theme = Theme::LIGHT;
        let mut list = List::new(
            ControlId::new("rows", 0),
            "Rows",
            ScrollerName("rows"),
            theme,
        );
        list.set_focused(page == ControlsPage::List);
        Self {
            page,
            fonts: Fonts::bundled(),
            state: None,
            theme,
            list,
            menu_page: MenuPage::new(),
            field_page: FieldPage::new(),
            dialog_page: DialogPage::new(),
            row_second_lines: BTreeMap::new(),
            calendar_page: CalendarPage::new(),
            requests: Vec::new(),
        }
    }

    /// The selection of the text field that has the keyboard's focus, in UTF-8 bytes of its text.
    #[must_use]
    pub fn field_selection(&self) -> Option<host_contract::InputSelection> {
        match self.page {
            ControlsPage::Field => Some(self.field_page.field_selection()),
            ControlsPage::Dialog => self.dialog_page.field_selection(),
            ControlsPage::List | ControlsPage::Menu | ControlsPage::Calendar => None,
        }
    }

    /// The page it shows.
    #[must_use]
    pub const fn page(&self) -> ControlsPage {
        self.page
    }

    fn follow_state(&mut self, state: HostState) {
        self.state = Some(state);
        self.theme = Theme::LIGHT.for_pointer(state.abilities.primary_pointer);
        self.menu_page.place(
            Rect::new(Point::new(0.0, 0.0), state.area.size),
            &self.theme,
        );
        match self.page {
            ControlsPage::Field => self.field_page.follow_state(state, &self.theme),
            ControlsPage::Dialog => self.dialog_page.follow_state(state, &self.theme),
            ControlsPage::Calendar => self.calendar_page.place(
                Rect::new(Point::new(0.0, 0.0), state.area.size),
                &self.theme,
            ),
            ControlsPage::List | ControlsPage::Menu => {}
        }
        if self.page != ControlsPage::List {
            self.requests.push(HostRequest::Frame);
            return;
        }
        let region = Rect::new(
            Point::new(0.0, 0.0),
            Size::new(LIST_PAGE_WIDTH, state.area.size.height),
        );
        self.list.place(ListPlace {
            region,
            shown: region,
            row_count: LIST_PAGE_ROWS,
            room_above: LIST_PAGE_ROOM,
            room_below: LIST_PAGE_ROOM,
        });
        self.requests.push(HostRequest::Frame);
    }

    fn give_rows(&mut self) {
        let wanted = self.list.rows_wanted();
        let rows = wanted
            .clone()
            .map(|index| {
                let number = index + 1;
                let mut actions = Vec::new();
                if number % LIST_PAGE_ROWS_PINNED_EVERY == 0 {
                    actions.push(RowAction {
                        control: "row pin",
                        label: "Pin".to_owned(),
                        picture: PIN,
                        shows: RowActionShows::Always,
                        destructive: false,
                    });
                }
                actions.push(RowAction {
                    control: "row remove",
                    label: "Remove".to_owned(),
                    picture: CROSS,
                    shows: RowActionShows::OnHover,
                    destructive: true,
                });
                ListRow {
                    key: u64::try_from(number).unwrap_or(u64::MAX),
                    first_line: format!("Row {number}"),
                    second_line: Some(
                        self.row_second_lines
                            .get(&index)
                            .cloned()
                            .unwrap_or_else(|| format!("Second line {number}")),
                    ),
                    actions,
                    swipe: None,
                }
            })
            .collect();
        self.list.set_rows(wanted.start, rows, &mut self.fonts);
    }

    fn take_activation(&mut self, activated: ListActivation, time: HostTime) {
        match activated {
            ListActivation::Row(row) => {
                self.list.mark(Some(row));
                self.list.reveal(row, time);
            }
            ListActivation::Action { row, action } => {
                let pinned = (row + 1) % LIST_PAGE_ROWS_PINNED_EVERY == 0;
                let label = if pinned && action == 0 {
                    "Pin"
                } else {
                    "Remove"
                };
                self.row_second_lines
                    .insert(row, format!("{label} pressed"));
            }
            ListActivation::Swiped(row) => {
                self.row_second_lines.insert(row, "Swiped".to_owned());
            }
            ListActivation::MenuWanted { row, at } => {
                self.row_second_lines
                    .insert(row, format!("Menu wanted at {} {}", at.x, at.y));
            }
        }
        self.give_rows();
        self.requests.push(HostRequest::Frame);
    }
}

impl App for ControlsApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        if let HostEventKind::Started(state) | HostEventKind::StateChanged(state) = &event.kind {
            self.follow_state(*state);
        }
        if self.page != ControlsPage::List {
            let (taken, redraw) = match self.page {
                ControlsPage::Field => self.field_page.handle_event(&event, &mut self.fonts),
                ControlsPage::Dialog => self.dialog_page.handle_event(&event, &mut self.fonts),
                ControlsPage::Calendar => self.calendar_page.handle_event(&event, &mut self.fonts),
                ControlsPage::List | ControlsPage::Menu => {
                    self.menu_page.handle_event(&event, &mut self.fonts)
                }
            };
            if redraw {
                self.requests.push(HostRequest::Frame);
            }
            return if taken {
                EventOutcome::Handled
            } else {
                EventOutcome::Ignored
            };
        }
        let response = self.list.handle_event(&event);
        if let Some(activated) = response.activated {
            self.take_activation(activated, event.time);
        }
        if response.redraw || response.activated.is_some() {
            self.requests.push(HostRequest::Frame);
        }
        self.give_rows();
        if response.taken {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        self.menu_page.advance(request.time);
        self.calendar_page.advance(request.time);
        self.dialog_page.advance(request.time, &mut self.fonts);
        self.list.advance(request.time);
        self.give_rows();
        let state = self
            .state
            .expect("the host starts the app before asking for a frame");
        let size = state.area.size;
        let mut display_list = DisplayList::new();
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), size),
            colour: PAPER,
        });
        if self.page == ControlsPage::Field {
            self.field_page
                .draw(&self.theme, &mut self.fonts, &mut display_list);
        } else if self.page == ControlsPage::Dialog {
            self.dialog_page.draw(&mut self.fonts, &mut display_list);
        } else if self.page == ControlsPage::Menu {
            self.menu_page.draw(&mut self.fonts, &mut display_list);
        } else if self.page == ControlsPage::Calendar {
            self.calendar_page.draw(&mut self.fonts, &mut display_list);
        } else {
            let hairline = f32::from(self.theme.sizes.sidebar_hairline_width);
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(
                    Point::new(LIST_PAGE_WIDTH - hairline, 0.0),
                    Size::new(hairline, size.height),
                ),
                colour: self.theme.pane_border,
            });
            self.list.draw(PAPER, &mut display_list);
        }
        Frame {
            size,
            scale: state.area.scale,
            display_list,
            paste_control: None,
            over_selection: DisplayList::new(),
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        match self.page {
            ControlsPage::Field => Some(self.field_page.text_input()),
            ControlsPage::Dialog => self.dialog_page.text_input(),
            ControlsPage::List | ControlsPage::Menu | ControlsPage::Calendar => None,
        }
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        let on_text = match self.page {
            ControlsPage::Field => self.field_page.text_contains(point),
            ControlsPage::Dialog => self.dialog_page.text_contains(point),
            ControlsPage::List | ControlsPage::Menu | ControlsPage::Calendar => false,
        };
        if on_text {
            return HitKind::Text;
        }
        if self.page == ControlsPage::Dialog && self.dialog_page.shows_dialog() {
            return HitKind::Toolbar;
        }
        let on_page = match self.page {
            ControlsPage::Field => self.field_page.contains(point),
            ControlsPage::Dialog => self.dialog_page.contains(point),
            ControlsPage::Calendar => self.calendar_page.contains(point),
            ControlsPage::List | ControlsPage::Menu => false,
        };
        if on_page || self.list.contains(point) || self.menu_page.contains(point) {
            HitKind::Control
        } else {
            HitKind::Background
        }
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.list.drain_requests(&mut self.requests);
        self.menu_page.drain_requests(&mut self.requests);
        self.field_page.drain_requests(&mut self.requests);
        self.dialog_page.drain_requests(&mut self.requests);
        self.calendar_page.drain_requests(&mut self.requests);
        if let Some(wake) = self.list.wake_at() {
            self.requests.push(HostRequest::WakeAt(wake));
        }
        requests.append(&mut self.requests);
    }
}

impl DescribesControls for ControlsApp {
    fn control_descriptions(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        if self.page == ControlsPage::Field {
            self.field_page.describe(&mut descriptions);
        } else if self.page == ControlsPage::Dialog {
            self.dialog_page.describe(&mut descriptions);
        } else if self.page == ControlsPage::Menu {
            self.menu_page.describe(&mut descriptions);
        } else if self.page == ControlsPage::Calendar {
            self.calendar_page.describe(&mut descriptions);
        } else {
            self.list.describe(None, &mut descriptions);
        }
        descriptions
    }
}
