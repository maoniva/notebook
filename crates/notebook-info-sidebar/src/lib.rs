//! What the info sidebar shows: a header beside each note in view, with the note's dates and its Note Actions
//! button, as views that follow the notebook view's scrolling, and the round info sidebar controls over its foot.
//!
//! `docs/design/sidebars.md` holds the design. Where the sidebar lies and how it moves is the interface kit's
//! `side_panels` view beside the notebook view and its `panes` view on a phone's strip, where the sidebar fills its own
//! pane with the paper.

mod controls;
mod controls_views;
mod dates;
mod header_places;
mod headers;
mod info_sidebar;
mod note_actions;
mod note_actions_views;
mod pressed_switch_label;
mod theme;
mod views;

pub use controls::{
    InfoSidebarControl, InfoSidebarControls, InfoSidebarSwitches, PressedSwitchLabel,
    capitals_words, spell_check_words,
};
pub use dates::date_words;
pub use header_places::{HeaderPlace, HeaderRoom, NoteContentOnScreen, place_headers};
pub use headers::{HeaderNote, InfoSidebarLook};
pub use info_sidebar::InfoSidebar;
pub use note_actions::{
    DayPickerPlace, NoteActionsItem, NoteActionsOpening, NoteActionsOverlay, NoteActionsShows,
    NoteDates, written_date_calendar,
};
pub use note_actions_views::{NoteActionsEvents, WRITTEN_DATE_DAY_PICKER};
pub use theme::{
    HEADER_HEIGHT, PIN_TOP_BELOW_COVERED_TOP, PIN_TOP_BELOW_HEADER_BAND,
    PRESSED_SWITCH_LABEL_SHOWS_FOR,
};
pub use views::{InfoSidebarProps, info_sidebar_beside, info_sidebar_on_strip};
