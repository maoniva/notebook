use notebook_model::NoteId;

/// How tall a note's header is.
pub const HEADER_HEIGHT: f32 = 44.0;

/// The highest a header of a note being read rises with a mouse: below the sidebar's header band of 42, and 12
/// more.
pub const PIN_TOP_WITH_A_MOUSE: f32 = 54.0;

/// Where a note's text, its blocks without its margins, lies on screen, from the top of its first line to the bottom
/// of its last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteTextOnScreen {
    /// The note.
    pub note: NoteId,
    /// The top of its first line.
    pub top: f32,
    /// The bottom of its last line.
    pub bottom: f32,
}

/// The room the headers are placed in, on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderRoom {
    /// The highest a header of a note being read rises: below the sidebar's header band.
    pub pin_top: f32,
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

/// Where the header of each note in `notes`, in notebook order, lies, for the notes whose text is in view between
/// the room's pin top and its bottom.
///
/// A header sits just above its note's first line, never rises above the pin top while its note is being read, and
/// leaves with its note, its bottom never below the note's last line nor the next note's header's top.
#[must_use]
pub fn place_headers(notes: &[NoteTextOnScreen], room: HeaderRoom) -> Vec<HeaderPlace> {
    let mut places = Vec::with_capacity(notes.len());
    let mut next_header_top = f32::INFINITY;
    for text in notes.iter().rev() {
        let top = (text.top - HEADER_HEIGHT)
            .max(room.pin_top)
            .min(text.bottom.min(next_header_top) - HEADER_HEIGHT);
        next_header_top = top;
        if text.bottom > room.pin_top && text.top < room.bottom {
            places.push(HeaderPlace {
                note: text.note,
                top,
            });
        }
    }
    places.reverse();
    places
}
