//! What the info sidebar shows: where each note's header sits beside its note, and the header's lines.
//!
//! `docs/design/sidebars.md` holds the design. Where the sidebar lies and how it moves is the interface kit's
//! `Sidebars`.

mod dates;
mod header_places;
mod info_sidebar;
mod note_actions;

pub use dates::{date_with_year_words, date_words, written_day_words};
pub use header_places::{
    HEADER_HEIGHT, HeaderPlace, HeaderRoom, NoteTextOnScreen, PIN_TOP_WITH_A_MOUSE, place_headers,
};
pub use info_sidebar::{HeaderNote, InfoSidebar, InfoSidebarScene, NoteActionsPress};
pub use note_actions::{
    NoteActions, NoteActionsChoice, NoteActionsOpening, NoteActionsResponse, NoteDates,
    written_date_calendar,
};
