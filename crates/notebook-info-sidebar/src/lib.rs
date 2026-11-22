//! What the info sidebar shows: where each note's header sits beside its note, and the header's lines.
//!
//! `docs/design/sidebars.md` holds the design. Where the sidebar lies and how it moves is the interface kit's
//! `Sidebars`.

mod dates;
mod header_places;

pub use dates::date_words;
pub use header_places::{HEADER_HEIGHT, HeaderPlace, HeaderRoom, NoteTextOnScreen, place_headers};
