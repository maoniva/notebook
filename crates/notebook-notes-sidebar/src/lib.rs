//! What the notes sidebar shows: its header, the notebook switcher, search and the note list, built from the
//! interface kit's views, whose presses send actions.
//!
//! `docs/design/sidebars.md` holds the design. The [`NotesSidebarHeader`] holds the note list filter button. The
//! [`NoteList`] is the kit's list with a row for each note of the notebook, its note preview over a date; a press on
//! a row names the action that goes to its note. The [`NotesSidebarControls`] lay out the search button, the
//! [`NotebookSwitcher`] and the new note button over the sidebar's foot, which the list's rows scroll under. The
//! switcher shows the current notebook's name and opens a menu of every notebook over its count of notes, with the
//! items that make, rename and delete one, each through a [`NotesSidebarDialog`]. The search button grows into the
//! search field, which searches the note list, whose rows are then the notes found, each over a [`search_snippet`].
//! Where the sidebar lies and how it moves is the interface kit's panes on a phone's strip and its side panels beside
//! the notebook view.

mod controls;
mod controls_views;
mod dialog_buttons;
mod header;
mod note_dialogs;
mod note_list;
mod note_list_rows;
mod notebook_dialogs;
mod notebook_switcher;
mod row_date;
mod row_menu;
mod row_pictures;
mod search_field;
mod search_snippet;
mod sidebar_dialogs;
mod sidebar_menus;
mod sidebar_views;
mod sidebar_words;
mod theme;

pub use controls::{CLOSE_SEARCH_BUTTON, NEW_NOTE_BUTTON, NotesSidebarControls};
pub use header::{
    NOTE_LIST_FILTER_BUTTON, NoteListFilterMenuOffers, NotesSidebarHeader, NotesSidebarHeaderPlace,
};
pub use note_dialogs::{NOTE_DIALOG, NoteDialogAsks};
pub use note_list::{
    NOTE_LIST_SCROLLER, NoteList, NoteListAnswer, NoteListAsk, NoteListBands, NoteListLook,
    NoteListPlace, NoteListProps, NoteRow, NoteRowAction, NoteRowPress, note_list,
};
pub use note_list_rows::{FoundNote, NoteListRows, NotesFound, found_gone};
pub use notebook_dialogs::{
    NOTEBOOK_DIALOG, NotebookDialogAnswer, NotebookDialogKind, NotebookDialogScene,
};
pub use notebook_switcher::{
    LibraryNotebooks, NOTEBOOK_SWITCHER, NotebookSwitcher, SwitcherLook, SwitcherPlace,
};
pub use row_date::row_date_in_order;
pub use row_menu::{
    NoteRowMenu, NoteRowMenuItem, NoteRowMenuOffers, NoteRowMenuProps, note_row_menu,
};
pub use search_field::SEARCH_FIELD;
pub use search_snippet::search_snippet;
pub use sidebar_dialogs::{
    NotesSidebarDialog, NotesSidebarDialogAnswer, NotesSidebarDialogAsks, NotesSidebarDialogOpener,
    NotesSidebarDialogProps, note_dialog_content, notes_sidebar_dialog,
};
pub use sidebar_menus::{
    NotesSidebarMenu, NotesSidebarMenuItem, NotesSidebarMenuOpener, NotesSidebarMenuProps,
    notes_sidebar_menu,
};
pub use sidebar_views::{
    NOTES_SIDEBAR, NotesSidebarButton, NotesSidebarLook, NotesSidebarProps, notes_sidebar_beside,
    notes_sidebar_on_strip,
};
