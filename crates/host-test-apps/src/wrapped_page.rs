use std::collections::BTreeMap;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    EventOutcome, HitKind, HostEvent, HostEventKind, HostRequest, HostState, HostTime,
    ScrollerName, TextInputDocument,
};
use interface_kit::{
    ControlDescriptions, ControlId, List, ListActivation, ListPlace, ListRow, Picture, PictureStep,
    RowAction, RowActionShows, Theme, WrappedControl,
};
use text_layout::Fonts;

use crate::calendar_page::CalendarPage;
use crate::controls_app::{
    ControlsPage, LIST_PAGE_ROOM, LIST_PAGE_ROWS, LIST_PAGE_ROWS_PINNED_EVERY, LIST_PAGE_WIDTH,
};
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

/// A page of today's controls, wrapped as one control of the view tree while the kit's controls move onto it.
#[derive(Debug)]
pub struct WrappedPage {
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

impl WrappedPage {
    /// The page `page` of controls.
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
            ControlsPage::List
            | ControlsPage::Menu
            | ControlsPage::Calendar
            | ControlsPage::Views
            | ControlsPage::Layer
            | ControlsPage::Animation => None,
        }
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
            ControlsPage::List
            | ControlsPage::Menu
            | ControlsPage::Views
            | ControlsPage::Layer
            | ControlsPage::Animation => {}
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

impl WrappedControl for WrappedPage {
    fn handle_event(&mut self, event: &HostEvent) -> EventOutcome {
        if let HostEventKind::Started(state) | HostEventKind::StateChanged(state) = &event.kind {
            self.follow_state(*state);
        }
        if self.page != ControlsPage::List {
            let (taken, redraw) = match self.page {
                ControlsPage::Field => self.field_page.handle_event(event, &mut self.fonts),
                ControlsPage::Dialog => self.dialog_page.handle_event(event, &mut self.fonts),
                ControlsPage::Calendar => self.calendar_page.handle_event(event, &mut self.fonts),
                ControlsPage::List
                | ControlsPage::Menu
                | ControlsPage::Views
                | ControlsPage::Layer
                | ControlsPage::Animation => self.menu_page.handle_event(event, &mut self.fonts),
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
        let response = self.list.handle_event(event);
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

    fn advance(&mut self, time: HostTime) {
        self.menu_page.advance(time);
        self.calendar_page.advance(time);
        self.dialog_page.advance(time, &mut self.fonts);
        self.list.advance(time);
        self.give_rows();
    }

    fn draw(&mut self, display_list: &mut DisplayList) {
        let state = self
            .state
            .expect("the host starts the app before asking for a frame");
        let size = state.area.size;
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), size),
            colour: PAPER,
        });
        if self.page == ControlsPage::Field {
            self.field_page
                .draw(&self.theme, &mut self.fonts, display_list);
        } else if self.page == ControlsPage::Dialog {
            self.dialog_page.draw(&mut self.fonts, display_list);
        } else if self.page == ControlsPage::Menu {
            self.menu_page.draw(&mut self.fonts, display_list);
        } else if self.page == ControlsPage::Calendar {
            self.calendar_page.draw(&mut self.fonts, display_list);
        } else {
            let hairline = f32::from(self.theme.sizes.sidebar_hairline_width);
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(
                    Point::new(LIST_PAGE_WIDTH - hairline, 0.0),
                    Size::new(hairline, size.height),
                ),
                colour: self.theme.pane_border,
            });
            self.list.draw(PAPER, display_list);
        }
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        let on_text = match self.page {
            ControlsPage::Field => self.field_page.text_contains(point),
            ControlsPage::Dialog => self.dialog_page.text_contains(point),
            ControlsPage::List
            | ControlsPage::Menu
            | ControlsPage::Calendar
            | ControlsPage::Views
            | ControlsPage::Layer
            | ControlsPage::Animation => false,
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
            ControlsPage::List
            | ControlsPage::Menu
            | ControlsPage::Views
            | ControlsPage::Layer
            | ControlsPage::Animation => false,
        };
        if on_page || self.list.contains(point) || self.menu_page.contains(point) {
            HitKind::Control
        } else {
            HitKind::Background
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        match self.page {
            ControlsPage::Field => Some(self.field_page.text_input()),
            ControlsPage::Dialog => self.dialog_page.text_input(),
            ControlsPage::List
            | ControlsPage::Menu
            | ControlsPage::Calendar
            | ControlsPage::Views
            | ControlsPage::Layer
            | ControlsPage::Animation => None,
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

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        if self.page == ControlsPage::Field {
            self.field_page.describe(descriptions);
        } else if self.page == ControlsPage::Dialog {
            self.dialog_page.describe(descriptions);
        } else if self.page == ControlsPage::Menu {
            self.menu_page.describe(descriptions);
        } else if self.page == ControlsPage::Calendar {
            self.calendar_page.describe(descriptions);
        } else {
            self.list.describe(None, descriptions);
        }
    }
}
