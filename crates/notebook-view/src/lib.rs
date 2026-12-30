//! The geometry of a notebook view: note views and their margins, note heights, the notebook height, block tops,
//! the viewport offset and the viewport anchor.
//!
//! [`NotebookView`] is pure arithmetic in whole pixels. It knows every note's height, exactly or as an estimate,
//! and the heights of one run of laid out blocks, and places them. What is on screen is placed from the viewport
//! anchor, so a height that changes above the viewport moves the viewport offset and never what is on screen.
//!
//! [`ScrollSpeed`] is how fast the viewport scrolls, and how many screens to read ahead on the side it scrolls to.
//!
//! [`DrawnPlaces`] finds drift between two frames: a block that moved on screen by other than the scroll.

mod drawn_places;
mod far_places;
mod note_contents_overlapping;
mod note_dates;
mod note_order;
mod note_view_margins;
mod notebook_view;
mod placing;
mod reading_line;
mod room_and_held_margins;
mod scroll_speed;
mod view_places;

pub use drawn_places::{DrawnPlaces, Drift};
pub use far_places::EstimatedPlace;
pub use note_contents_overlapping::NoteContentPlace;
pub use note_view_margins::{NoteSpacing, NoteViewMargins};
pub use notebook_view::{
    CoveredEnds, LaidOutBlock, LaidOutRun, NoteEntry, NotebookView, PlacedBlock, ViewportAnchor,
};
pub use scroll_speed::{MOST_SCREENS_READ_AHEAD, ScrollSpeed};
