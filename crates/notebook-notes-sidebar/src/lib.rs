//! What the notes sidebar shows: its header, the notebook switcher, search and the note list, built from interface
//! kit controls that name actions.
//!
//! `docs/design/sidebars.md` holds the design. The [`NotesSidebarHeader`] holds the New Note button. The [`NoteList`] is the kit's list with a row for each note of the
//! notebook, its note preview over a date, under a count line; a press on a row names the action that goes to its
//! note. The notebook switcher and search are the tickets after it. Where the sidebar lies and how it moves is the
//! interface kit's `Sidebars`.

mod count_line;
mod header;
mod note_list;
mod row_date;

pub use header::{NotesSidebarHeader, NotesSidebarHeaderPlace, NotesSidebarHeaderResponse};
pub use note_list::{NoteList, NoteListPlace, NoteListResponse};
pub use row_date::row_date;
