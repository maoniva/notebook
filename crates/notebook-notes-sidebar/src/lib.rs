//! What the notes sidebar shows: its header, the notebook switcher, search and the note list, built from interface
//! kit controls that name actions.
//!
//! `docs/design/sidebars.md` holds the design. The [`NotesSidebarHeader`] holds the New Note button. The
//! [`NoteList`] is the kit's list with a row for each note of the notebook, its note preview over a date; a press on
//! a row names the action that goes to its note. The [`NotebookSwitcher`] at the sidebar's foot shows the current
//! notebook's name and note count and opens a menu of every notebook, with the items that make, rename and delete
//! one, each through a [`NotebookDialog`]. Search is a ticket after it. Where the sidebar
//! lies and how it moves is the interface kit's `Sidebars`.

mod header;
mod note_dialogs;
mod note_list;
mod notebook_dialogs;
mod notebook_switcher;
mod row_date;
mod row_menu;
mod row_pictures;
mod sidebar_words;

pub use header::{
    HeaderAsk, NoteOrderMenuOffers, NotesSidebarHeader, NotesSidebarHeaderPlace,
    NotesSidebarHeaderResponse,
};
pub use note_dialogs::{NOTE_DIALOG, NoteDialog, NoteDialogAsks};
pub use note_list::{NoteList, NoteListAsk, NoteListPlace, NoteListResponse, NoteListRows};
pub use notebook_dialogs::{
    NOTEBOOK_DIALOG, NotebookDialog, NotebookDialogAnswer, NotebookDialogKind,
    NotebookDialogResponse,
};
pub use notebook_switcher::{
    CountedNotes, NOTEBOOK_SWITCHER, NOTEBOOK_SWITCHER_BAND, NotebookSwitcher, SwitcherChoice,
    SwitcherPlace, SwitcherResponse, opens_menu,
};
pub use row_date::{row_date, row_date_in_order};
pub use row_menu::{NoteRowMenu, NoteRowMenuOffers, NoteRowMenuResponse};
