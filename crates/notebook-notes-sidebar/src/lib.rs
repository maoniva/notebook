//! What the notes sidebar shows: its header, the notebook switcher, search and the note list, built from interface
//! kit controls that name actions.
//!
//! `docs/design/sidebars.md` holds the design. The [`NotesSidebarHeader`] holds the New Note button. The
//! [`NoteList`] is the kit's list with a row for each note of the notebook, its note preview over a date; a press on
//! a row names the action that goes to its note. The [`NotebookSwitcher`] at the sidebar's foot shows the current
//! notebook's name and note count and opens a menu of every notebook, with the items that make, rename and delete
//! one, each through a [`NotebookDialog`]. The [`SearchField`] below the header searches the note list, whose rows
//! are then the notes found, each over a [`search_snippet`]. The [`SyncStatusLine`] below the switcher says how sync
//! stands, on a device that syncs. Where the sidebar lies and how it moves is the interface
//! kit's `Sidebars`.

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
mod sidebar_words;
mod strip_layout;
mod sync_status_line;
mod theme;

pub use header::{
    HeaderAsk, NoteOrderMenuOffers, NotesSidebarHeader, NotesSidebarHeaderPlace,
    NotesSidebarHeaderResponse,
};
pub use note_dialogs::{NOTE_DIALOG, NoteDialog, NoteDialogAsks};
pub use note_list::{
    NoteList, NoteListAsk, NoteListBands, NoteListPlace, NoteListResponse, strip_trailing_gutter,
};
pub use note_list_rows::{NoteListRows, SearchRow};
pub use notebook_dialogs::{
    NOTEBOOK_DIALOG, NotebookDialog, NotebookDialogAnswer, NotebookDialogKind,
    NotebookDialogResponse, NotebookDialogScene,
};
pub use notebook_switcher::{
    CountedNotes, LibraryNotebooks, NOTEBOOK_SWITCHER, NOTEBOOK_SWITCHER_BAND, NotebookSwitcher,
    SwitcherChoice, SwitcherPlace, SwitcherResponse, TitlePlace, title_scale,
};
pub use row_date::{row_date, row_date_in_order};
pub use row_menu::{NoteRowMenu, NoteRowMenuOffers, NoteRowMenuOpening, NoteRowMenuResponse};
pub use search_field::{SEARCH_FIELD, SearchField, search_band};
pub use search_snippet::search_snippet;
pub use strip_layout::NotesSidebarOnStrip;
pub use sync_status_line::{SYNC_STATUS_LINE, SyncStatusLine, SyncStatusPlace, sync_status_words};
