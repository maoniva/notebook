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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowMenuItem {
    Delete,
    Restore,
    DeletePermanently,
    Duplicate,
    MoveTo(usize),
    CopyTo(usize),
}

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

/// How a row's menu opens: on which note's row, labelled with its note preview, with the items `offers` gives, at a
/// point inside a room, in a theme, at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteRowMenuOpening<'a> {
    /// The row's note.
    pub note: NoteId,
    /// The row's note preview, which labels the menu.
    pub label: &'a str,
    /// Which row it opens on, which decides its items.
    pub offers: NoteRowMenuOffers<'a>,
    /// The point it opens at.
    pub at: Point,
    /// The room it stays inside.
    pub within: Rect,
    /// The theme it is drawn in.
    pub theme: Theme,
    /// When it opens.
    pub time: HostTime,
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
    menu: Menu<RowMenuItem>,
    time: HostTime,
}

impl NoteRowMenu {
    /// Opens the menu of a row as `opening` says.
    #[must_use]
    pub fn open(opening: NoteRowMenuOpening<'_>, fonts: &mut Fonts) -> Self {
        let NoteRowMenuOpening {
            note,
            label,
            offers,
            at,
            within,
            theme,
            time,
        } = opening;
        let mut other_notebooks = Vec::new();
        let items = match offers {
            NoteRowMenuOffers::Deleted => vec![
                MenuItem::item(RowMenuItem::Restore, "Restore"),
                MenuItem::item(RowMenuItem::DeletePermanently, "Delete Permanently…").destructive(),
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
        let note = self.note;
        let ask = response.chosen.and_then(|item| match item {
            RowMenuItem::Delete => Some(NoteListAsk::Delete(note)),
            RowMenuItem::Restore => Some(NoteListAsk::Restore(note)),
            RowMenuItem::DeletePermanently => Some(NoteListAsk::DeletePermanently(note)),
            RowMenuItem::Duplicate => Some(NoteListAsk::Duplicate(note)),
            RowMenuItem::MoveTo(place) => {
                let to = *self.other_notebooks.get(place)?;
                Some(NoteListAsk::Move { note, to })
            }
            RowMenuItem::CopyTo(place) => {
                let to = *self.other_notebooks.get(place)?;
                Some(NoteListAsk::Copy { note, to })
            }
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

fn note_items(other_notebooks: &[NotebookSummary]) -> Vec<MenuItem<RowMenuItem>> {
    let notebook_items = |item: fn(usize) -> RowMenuItem| {
        other_notebooks
            .iter()
            .enumerate()
            .map(|(place, notebook)| MenuItem::item(item(place), &notebook.name))
            .collect()
    };
    let mut items = Vec::new();
    if !other_notebooks.is_empty() {
        items.push(MenuItem::Submenu {
            label: "Move to Notebook".to_owned(),
            items: notebook_items(RowMenuItem::MoveTo),
        });
        items.push(MenuItem::Submenu {
            label: "Copy to Notebook".to_owned(),
            items: notebook_items(RowMenuItem::CopyTo),
        });
    }
    items.push(MenuItem::item(RowMenuItem::Duplicate, "Duplicate"));
    items.push(MenuItem::item(RowMenuItem::Delete, "Delete").destructive());
    items
}
