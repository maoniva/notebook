//! What the info sidebar shows: a header beside each note in view, with the note's dates and its Note Actions
//! button, as views that follow the notebook view's scrolling.
//!
//! `docs/design/sidebars.md` holds the design. Where the sidebar lies and how it moves is the interface kit's
//! `Sidebars` beside the notebook view and its `Panes` on a phone's strip, where the sidebar fills its own pane with
//! the paper and draws the pane border down its left edge.

mod dates;
mod header_places;
mod headers;
mod info_sidebar;
mod note_actions;
mod note_actions_views;
mod theme;
mod views;

pub use dates::{date_with_year_words, date_words, written_day_words};
pub use header_places::{HeaderPlace, HeaderRoom, NoteTextOnScreen, place_headers};
pub use headers::{HeaderNote, InfoSidebarLook};
pub use info_sidebar::{InfoSidebar, is_note_actions_button};
pub use note_actions::{
    NoteActionsItem, NoteActionsOpening, NoteActionsOverlay, NoteActionsShows, NoteDates,
    WRITTEN_DATE_CANCEL, WRITTEN_DATE_SET, written_date_calendar,
};
pub use note_actions_views::NoteActionsEvents;
pub use theme::{HEADER_HEIGHT, PIN_TOP_WITH_A_MOUSE};
pub use views::{InfoSidebarProps, info_sidebar};
