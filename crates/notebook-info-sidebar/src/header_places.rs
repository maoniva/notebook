use notebook_model::NoteId;

use crate::theme::HEADER_HEIGHT;

/// Where a note's content, its note date and its blocks without its margins, lies on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteContentOnScreen {
    /// The note.
    pub note: NoteId,
    /// The top of its note date when one shows, else of its first block.
    pub top: f32,
    /// The bottom of its last line.
    pub bottom: f32,
}

/// The room the headers are placed in, on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderRoom {
    /// The highest a header rises while its note's text runs on below it.
    pub pin_top: f32,
    /// Where the headers are cut at the top.
    pub cut_top: f32,
    /// The bottom of the area.
    pub bottom: f32,
}

/// Where a note's header lies on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderPlace {
    /// The note.
    pub note: NoteId,
    /// The header's top.
    pub top: f32,
}

/// Where the header of each note in `notes`, in notebook order, lies, for the headers any part of which lies between
/// the room's cut at the top and its bottom.
///
/// A header's top is level with its note's. It is held at the pin top while its note's text runs on below it, until the
/// last line takes it up, and gives way upwards to the next note's header where the two would overlap.
#[must_use]
pub fn place_headers(notes: &[NoteContentOnScreen], room: HeaderRoom) -> Vec<HeaderPlace> {
    let mut places = Vec::with_capacity(notes.len());
    let mut next_header_top = f32::INFINITY;
    for content in notes.iter().rev() {
        let held_top = room.pin_top.min(content.bottom - HEADER_HEIGHT);
        let top = content
            .top
            .max(held_top)
            .min(next_header_top - HEADER_HEIGHT);
        next_header_top = top;
        if top + HEADER_HEIGHT > room.cut_top && top < room.bottom {
            places.push(HeaderPlace {
                note: content.note,
                top,
            });
        }
    }
    places.reverse();
    places
}
