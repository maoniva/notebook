use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{HostEvent, HostRequest, HostTime};
use interface_kit::{
    ControlDescriptions, ControlId, Menu, MenuContent, MenuFrom, MenuItem, MenuOpening, Theme,
};
use notebook_model::NoteId;
use text_layout::Fonts;

use crate::note_list::NoteListAsk;

const ROW_MENU: ControlId = ControlId::new("note row menu", 0);
const DELETE_ITEM: u32 = 0;
const RESTORE_ITEM: u32 = 1;
const DELETE_PERMANENTLY_ITEM: u32 = 2;

/// What a choice in a row's menu did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NoteRowMenuResponse {
    /// The event was the menu's, so nothing under it takes it.
    pub taken: bool,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
    /// What the item chosen asks, as the row's own action would.
    pub ask: Option<NoteListAsk>,
}

/// The menu a secondary press opens on a note list row: Delete on a row of the notebook's notes, and Restore and
/// Delete Permanently on a row of Recently Deleted.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteRowMenu {
    note: NoteId,
    menu: Menu,
    time: HostTime,
}

impl NoteRowMenu {
    /// Opens the menu of `note`'s row, labelled with its note preview, at `at`, inside `within`, for a note in
    /// Recently Deleted when `deleted`.
    #[must_use]
    pub fn open(
        (note, label, deleted): (NoteId, &str, bool),
        (at, within): (Point, Rect),
        (theme, time): (Theme, HostTime),
        fonts: &mut Fonts,
    ) -> Self {
        let items = if deleted {
            vec![
                MenuItem::item(RESTORE_ITEM, "Restore"),
                MenuItem::item(DELETE_PERMANENTLY_ITEM, "Delete Permanently…").destructive(),
            ]
        } else {
            vec![MenuItem::item(DELETE_ITEM, "Delete").destructive()]
        };
        let menu = Menu::open(
            MenuContent {
                id: ROW_MENU,
                label: label.to_owned(),
                items,
            },
            MenuOpening {
                from: MenuFrom::Point(at),
                within,
                by_key: false,
                time,
            },
            theme,
            fonts,
        );
        Self { note, menu, time }
    }

    /// Takes an event while it is open, which is offered every event first, and turns a choice into what it asks.
    pub fn handle_event(&mut self, event: &HostEvent) -> Option<NoteRowMenuResponse> {
        self.time = self.time.max(event.time);
        if !self.menu.is_open() {
            return None;
        }
        let response = self.menu.handle_event(event);
        let ask = response.chosen.and_then(|key| match key {
            DELETE_ITEM => Some(NoteListAsk::Delete(self.note)),
            RESTORE_ITEM => Some(NoteListAsk::Restore(self.note)),
            DELETE_PERMANENTLY_ITEM => Some(NoteListAsk::DeletePermanently(self.note)),
            _ => None,
        });
        Some(NoteRowMenuResponse {
            taken: response.taken,
            redraw: response.redraw,
            ask,
        })
    }

    /// Whether it is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.menu.is_open()
    }

    /// Closes it at `time`.
    pub fn close(&mut self, time: HostTime) {
        self.menu.close(time);
    }

    /// Moves it on to `time`, and says whether it has gone, so that its user lets go of it.
    pub fn advance(&mut self, time: HostTime) -> bool {
        self.time = time;
        self.menu.advance(time);
        self.menu.is_gone(time)
    }

    /// What it asks of the host, as it was last moved on.
    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.menu.drain_requests(self.time, requests);
    }

    /// Whether `point` lies on it.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        self.menu.contains(point)
    }

    /// Adds it to a display list as it looks at `time`, over everything else.
    pub fn draw(&self, time: HostTime, display_list: &mut DisplayList) {
        self.menu.draw(time, display_list);
    }

    /// Adds it, inside `parent`, the notes sidebar.
    pub fn describe(&self, parent: ControlId, descriptions: &mut ControlDescriptions) {
        self.menu.describe(Some(parent), descriptions);
    }
}
