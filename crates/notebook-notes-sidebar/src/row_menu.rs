use geometry::Point;
use interface_kit::{
    ControlId, MenuContent, MenuEvents, MenuFrom, MenuItem, MenuOpenedBy, MenuShown, View, menu,
};
use notebook_model::{NoteId, NotebookId, NotebookSummary};
use reactive_values::{Derived, Readable, derived};

use crate::note_list::{NoteListAsk, NoteListLook};
use crate::sidebar_menus::NotesSidebarMenuItem;

const ROW_MENU: ControlId = ControlId::new("note row menu", 0);

/// An item of a note list row's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteRowMenuItem {
    /// Delete, on a row of the notebook's notes.
    Delete,
    /// Restore, on a row of Recently Deleted.
    Restore,
    /// Delete Permanently…, on a row of Recently Deleted.
    DeletePermanently,
    /// Duplicate.
    Duplicate,
    /// Move to the notebook at this place among the other notebooks.
    MoveTo(usize),
    /// Copy to the notebook at this place among the other notebooks.
    CopyTo(usize),
}

/// Which row a menu opens on, which decides its items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteRowMenuOffers {
    /// A row of the notebook's notes, which can go to the other notebooks, every notebook but this one by name.
    Note {
        /// The notebooks the note can be moved or copied to.
        other_notebooks: Vec<NotebookSummary>,
    },
    /// A row of Recently Deleted.
    Deleted,
}

/// The menu a secondary press opened on a note list row: on which row and note, labelled with its note preview, with
/// the items `offers` gives, at a point of the app area.
///
/// On a row of the notebook's notes it holds Move to Notebook and Copy to Notebook, each a submenu of the other
/// notebooks and missing while there is none, then Duplicate and Delete; on a row of Recently Deleted, Restore and
/// Delete Permanently. It is an overlay of its row, so it goes when its row does.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteRowMenu {
    /// The key of the row it opened on.
    pub row: u64,
    /// The row's note.
    pub note: NoteId,
    /// The row's note preview, which labels the menu.
    pub label: String,
    /// Which row it opens on, which decides its items.
    pub offers: NoteRowMenuOffers,
    /// The point it opens at.
    pub at: Point,
}

impl NoteRowMenu {
    /// What the item `item` asks, as the row's own action would.
    #[must_use]
    pub fn ask_of(&self, item: NoteRowMenuItem) -> Option<NoteListAsk> {
        let note = self.note;
        let other = |place: usize| match &self.offers {
            NoteRowMenuOffers::Note { other_notebooks } => {
                other_notebooks.get(place).map(|notebook| notebook.id)
            }
            NoteRowMenuOffers::Deleted => None,
        };
        let to: Option<NotebookId>;
        Some(match item {
            NoteRowMenuItem::Delete => NoteListAsk::Delete(note),
            NoteRowMenuItem::Restore => NoteListAsk::Restore(note),
            NoteRowMenuItem::DeletePermanently => NoteListAsk::DeletePermanently(note),
            NoteRowMenuItem::Duplicate => NoteListAsk::Duplicate(note),
            NoteRowMenuItem::MoveTo(place) => {
                to = other(place);
                NoteListAsk::Move { note, to: to? }
            }
            NoteRowMenuItem::CopyTo(place) => {
                to = other(place);
                NoteListAsk::Copy { note, to: to? }
            }
        })
    }

    fn shown(&self) -> MenuShown<NotesSidebarMenuItem> {
        let items = match &self.offers {
            NoteRowMenuOffers::Deleted => vec![
                MenuItem::item(row_item(NoteRowMenuItem::Restore), "Restore"),
                MenuItem::item(
                    row_item(NoteRowMenuItem::DeletePermanently),
                    "Delete Permanently…",
                )
                .destructive(),
            ],
            NoteRowMenuOffers::Note { other_notebooks } => note_items(other_notebooks),
        };
        MenuShown {
            content: MenuContent {
                id: ROW_MENU,
                label: self.label.clone(),
                items,
            },
            from: MenuFrom::Point(self.at),
            opened_by: MenuOpenedBy::Press,
        }
    }
}

/// What a note list row's menu is given: how the note list shows, which holds the menu open on one of its rows, and
/// the actions the menu sends.
#[derive(Debug)]
pub struct NoteRowMenuProps<A> {
    /// How the note list shows.
    pub look: Derived<NoteListLook>,
    /// The action of an item chosen.
    pub chosen: fn(NotesSidebarMenuItem) -> A,
    /// The action of the menu closing.
    pub closed: fn() -> A,
}

impl<A> Clone for NoteRowMenuProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for NoteRowMenuProps<A> {}

/// A note list row's menu, as the kit's menu view, an overlay of its row.
#[must_use]
pub fn note_row_menu<A: 'static>(props: NoteRowMenuProps<A>) -> View<A> {
    let look = props.look;
    let shown = derived("note row menu shown", move || {
        look.with(|look| look.row_menu.as_ref().map(NoteRowMenu::shown))
            .unwrap_or_else(MenuShown::empty)
    });
    menu(
        shown,
        MenuEvents {
            chosen: props.chosen,
            closed: props.closed,
        },
    )
}

const fn row_item(item: NoteRowMenuItem) -> NotesSidebarMenuItem {
    NotesSidebarMenuItem::Row(item)
}

fn note_items(other_notebooks: &[NotebookSummary]) -> Vec<MenuItem<NotesSidebarMenuItem>> {
    let notebook_items = |item: fn(usize) -> NoteRowMenuItem| {
        other_notebooks
            .iter()
            .enumerate()
            .map(|(place, notebook)| MenuItem::item(row_item(item(place)), &notebook.name))
            .collect()
    };
    let mut items = Vec::new();
    if !other_notebooks.is_empty() {
        items.push(MenuItem::Submenu {
            label: "Move to Notebook".to_owned(),
            items: notebook_items(NoteRowMenuItem::MoveTo),
        });
        items.push(MenuItem::Submenu {
            label: "Copy to Notebook".to_owned(),
            items: notebook_items(NoteRowMenuItem::CopyTo),
        });
    }
    items.push(MenuItem::item(
        row_item(NoteRowMenuItem::Duplicate),
        "Duplicate",
    ));
    items.push(MenuItem::item(row_item(NoteRowMenuItem::Delete), "Delete").destructive());
    items
}
