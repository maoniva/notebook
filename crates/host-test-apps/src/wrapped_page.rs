use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect};
use host_contract::{
    EventOutcome, HitKind, HostEvent, HostEventKind, HostRequest, HostState, HostTime,
    TextInputDocument,
};
use interface_kit::{
    ControlDescriptions, Theme, WrappedControl,
};
use text_layout::Fonts;

use crate::calendar_page::CalendarPage;
use crate::controls_app::ControlsPage;
use crate::dialog_page::DialogPage;
use crate::field_page::FieldPage;
use crate::list_page::PAPER;
use crate::menu_page::MenuPage;

/// A page of today's controls, wrapped as one control of the view tree while the kit's controls move onto it. The list
/// page and the pages of views are views, not wrapped.
#[derive(Debug)]
pub struct WrappedPage {
    page: ControlsPage,
    fonts: Fonts,
    state: Option<HostState>,
    theme: Theme,
    menu_page: MenuPage,
    field_page: FieldPage,
    dialog_page: DialogPage,
    calendar_page: CalendarPage,
    requests: Vec<HostRequest>,
}

impl WrappedPage {
    /// The page `page` of controls.
    #[must_use]
    pub fn new(page: ControlsPage) -> Self {
        let theme = Theme::LIGHT;
        Self {
            page,
            fonts: Fonts::bundled(),
            state: None,
            theme,
            menu_page: MenuPage::new(),
            field_page: FieldPage::new(),
            dialog_page: DialogPage::new(),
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
            | ControlsPage::Layer => None,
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
            ControlsPage::List | ControlsPage::Menu | ControlsPage::Views | ControlsPage::Layer => {
            }
        }
        self.requests.push(HostRequest::Frame);
    }
}

impl WrappedControl for WrappedPage {
    fn handle_event(&mut self, event: &HostEvent) -> EventOutcome {
        if let HostEventKind::Started(state) | HostEventKind::StateChanged(state) = &event.kind {
            self.follow_state(*state);
        }
        let (taken, redraw) = match self.page {
            ControlsPage::Field => self.field_page.handle_event(event, &mut self.fonts),
            ControlsPage::Dialog => self.dialog_page.handle_event(event, &mut self.fonts),
            ControlsPage::Calendar => self.calendar_page.handle_event(event, &mut self.fonts),
            ControlsPage::List
            | ControlsPage::Menu
            | ControlsPage::Views
            | ControlsPage::Layer => self.menu_page.handle_event(event, &mut self.fonts),
        };
        if redraw {
            self.requests.push(HostRequest::Frame);
        }
        if taken {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }

    fn advance(&mut self, time: HostTime) {
        self.menu_page.advance(time);
        self.calendar_page.advance(time);
        self.dialog_page.advance(time, &mut self.fonts);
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
            | ControlsPage::Layer => false,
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
            ControlsPage::List | ControlsPage::Menu | ControlsPage::Views | ControlsPage::Layer => {
                false
            }
        };
        if on_page || self.menu_page.contains(point) {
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
            | ControlsPage::Layer => None,
        }
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.menu_page.drain_requests(&mut self.requests);
        self.field_page.drain_requests(&mut self.requests);
        self.dialog_page.drain_requests(&mut self.requests);
        self.calendar_page.drain_requests(&mut self.requests);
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
        }
    }
}
