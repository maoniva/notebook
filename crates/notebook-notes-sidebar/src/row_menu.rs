use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{HostEvent, HostRequest, HostTime};
use interface_kit::{
    ControlDescriptions, ControlId, Menu, MenuContent, MenuFrom, MenuItem, MenuOpening, Theme,
};
use notebook_model::{NoteId, NotebookId};
use notebook_store::NotebookSummary;
use text_layout::Fonts;

use crate::note_list::NoteListAsk;

const ROW_MENU: ControlId = ControlId::new("note row menu", 0);
const DELETE_ITEM: u32 = 0;
const RESTORE_ITEM: u32 = 1;
const DELETE_PERMANENTLY_ITEM: u32 = 2;
const DUPLICATE_ITEM: u32 = 3;
const FIRST_MOVE_ITEM: u32 = 1_000;
const FIRST_COPY_ITEM: u32 = 2_000;

/// Which row a menu opens on, which decides its items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteRowMenuOffers<'a> {
    /// A row of the notebook's notes, which can go to `other_notebooks`, every notebook but this one by name.
    Note {
        /// The notebooks the note can be moved or copied to.
        other_notebooks: &'a [NotebookSummary],
    },
    /// A row of Recently Deleted.
    Deleted,
}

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

/// The menu a secondary press opens on a note list row.
///
/// On a row of the notebook's notes it holds Move to Notebook and Copy to Notebook, each a submenu of the other
/// notebooks and missing while there is none, then Duplicate and Delete; on a row of Recently Deleted, Restore and
/// Delete Permanently.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteRowMenu {
    note: NoteId,
    other_notebooks: Vec<NotebookId>,
    menu: Menu,
    time: HostTime,
}

impl NoteRowMenu {
    /// Opens the menu of `note`'s row, labelled with its note preview, at `at`, inside `within`, with the items
    /// `offers` gives.
    #[must_use]
    pub fn open(
        (note, label, offers): (NoteId, &str, NoteRowMenuOffers<'_>),
        (at, within): (Point, Rect),
        (theme, time): (Theme, HostTime),
        fonts: &mut Fonts,
    ) -> Self {
        let mut other_notebooks = Vec::new();
        let items = match offers {
            NoteRowMenuOffers::Deleted => vec![
                MenuItem::item(RESTORE_ITEM, "Restore"),
                MenuItem::item(DELETE_PERMANENTLY_ITEM, "Delete Permanently…").destructive(),
            ],
            NoteRowMenuOffers::Note {
                other_notebooks: others,
            } => {
                other_notebooks = others.iter().map(|notebook| notebook.id).collect();
                note_items(others)
            }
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
        Self {
            note,
            other_notebooks,
            menu,
            time,
        }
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
            DUPLICATE_ITEM => Some(NoteListAsk::Duplicate(self.note)),
            _ => self.notebook_ask(key),
        });
        Some(NoteRowMenuResponse {
            taken: response.taken,
            redraw: response.redraw,
            ask,
        })
    }

    fn notebook_ask(&self, key: u32) -> Option<NoteListAsk> {
        let (first, ask): (u32, fn(NoteId, NotebookId) -> NoteListAsk) = if key >= FIRST_COPY_ITEM {
            (FIRST_COPY_ITEM, |note, to| NoteListAsk::Copy { note, to })
        } else {
            (FIRST_MOVE_ITEM, |note, to| NoteListAsk::Move { note, to })
        };
        let place = usize::try_from(key.checked_sub(first)?).ok()?;
        Some(ask(self.note, *self.other_notebooks.get(place)?))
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

fn note_items(other_notebooks: &[NotebookSummary]) -> Vec<MenuItem> {
    let notebook_items = |first: u32| {
        (first..)
            .zip(other_notebooks)
            .map(|(key, notebook)| MenuItem::item(key, &notebook.name))
            .collect()
    };
    let mut items = Vec::new();
    if !other_notebooks.is_empty() {
        items.push(MenuItem::Submenu {
            label: "Move to Notebook".to_owned(),
            items: notebook_items(FIRST_MOVE_ITEM),
        });
        items.push(MenuItem::Submenu {
            label: "Copy to Notebook".to_owned(),
            items: notebook_items(FIRST_COPY_ITEM),
        });
    }
    items.push(MenuItem::item(DUPLICATE_ITEM, "Duplicate"));
    items.push(MenuItem::item(DELETE_ITEM, "Delete").destructive());
    items
}
