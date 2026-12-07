use interface_kit::{MenuEvents, MenuShown, View, menu};
use notebook_model::{NoteOrder, NotebookId};
use reactive_values::{Reactive, Readable, derived};

use crate::note_list::NoteListLook;
use crate::row_menu::NoteRowMenuItem;

/// An item of a menu of the notes sidebar: a note list row's, the notebook switcher's or the note order menu's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotesSidebarMenuItem {
    /// An item of a note list row's menu.
    Row(NoteRowMenuItem),
    /// A notebook of the notebook switcher's menu, which opens it.
    Notebook(NotebookId),
    /// New Notebook…, which asks for a name in a dialog.
    NewNotebook,
    /// Rename Notebook…, which asks for a name in a dialog.
    RenameNotebook,
    /// Delete Notebook…, which asks first in a dialog.
    DeleteNotebook,
    /// A note order of the note order menu.
    NoteOrder(NoteOrder),
    /// Recently Deleted, which shows the notes deleted from the notebook.
    RecentlyDeleted,
    /// Back to Notes, which shows the notebook's notes again.
    BackToNotes,
    /// Delete All…, which asks first in a dialog.
    DeleteAll,
}

/// The control of the notes sidebar a menu opens from, whose overlay it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotesSidebarMenuOpener {
    /// The notebook switcher.
    NotebookSwitcher,
    /// The note order button.
    NoteOrder,
}

/// A menu open on the notebook switcher or the note order button: which one opened it, and what it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct NotesSidebarMenu {
    /// The control it opened from.
    pub opener: NotesSidebarMenuOpener,
    /// Its items, where it opens from and whether a key opened it.
    pub shown: MenuShown<NotesSidebarMenuItem>,
}

/// What a menu of the notes sidebar's controls is given: the menu open, the control it is the overlay of, and the
/// actions it sends.
#[derive(Debug)]
pub struct NotesSidebarMenuProps<A> {
    /// How the note list shows, which holds the menu open on one of the sidebar's controls.
    pub look: Reactive<NoteListLook>,
    /// The control this overlay belongs to.
    pub opener: NotesSidebarMenuOpener,
    /// The action of an item chosen.
    pub chosen: fn(NotesSidebarMenuItem) -> A,
    /// The action of the menu closing.
    pub closed: fn() -> A,
}

impl<A> Clone for NotesSidebarMenuProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for NotesSidebarMenuProps<A> {}

impl<A: 'static> NotesSidebarMenuProps<A> {
    /// Whether the menu of this overlay's control is open.
    #[must_use]
    pub fn is_open(self) -> reactive_values::Derived<bool> {
        let (look, opener) = (self.look, self.opener);
        derived("notes sidebar menu open", move || {
            look.with(|look| (look.menu.as_ref()).is_some_and(|menu| menu.opener == opener))
        })
    }
}

/// The menu of one of the notes sidebar's controls, as the kit's menu view, an overlay of that control.
#[must_use]
pub fn notes_sidebar_menu<A: 'static>(props: NotesSidebarMenuProps<A>) -> View<A> {
    let (look, opener) = (props.look, props.opener);
    let shown = derived("notes sidebar menu shown", move || {
        look.with(|look| {
            (look.menu.as_ref())
                .filter(|open| open.opener == opener)
                .map_or_else(empty_menu, |open| open.shown.clone())
        })
    });
    menu(
        shown,
        MenuEvents {
            chosen: props.chosen,
            closed: props.closed,
        },
    )
}

/// A menu of no items, which a menu view shows for the moment it is mounted with no menu open.
#[must_use]
pub const fn empty_menu<K>() -> MenuShown<K> {
    MenuShown {
        content: interface_kit::MenuContent {
            id: interface_kit::ControlId::new("empty menu", 0),
            label: String::new(),
            items: Vec::new(),
        },
        from: interface_kit::MenuFrom::Point(geometry::Point::new(0.0, 0.0)),
        by_key: false,
    }
}
