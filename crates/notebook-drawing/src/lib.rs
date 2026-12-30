//! Turns blocks into display lists, with the notebook view's theme and typography, and estimated note heights. It
//! owns the text layout environment, with the type settings a typography is made from.
//!
//! [`lay_out_block`] lays a block out in a text layout environment, and [`draw_viewport`] draws what a
//! [`NotebookView`](notebook_view::NotebookView)'s viewport shows: the blocks at their block tops and the note
//! separators, over the paper, with the selection behind the text it covers, and
//! [`draw_viewport_with_moved_blocks`] with some blocks drawn away from their places, as a list drag draws them.
//! [`caret_rect_in_viewport`] and [`draw_caret`] place the caret over it, [`caret_rect_where_laid_out`] places it
//! beyond the viewport too, and [`draw_composing_underlines`] underlines composing text. [`lay_out_note_date`] and
//! [`draw_note_dates`] do the same for the note date above a note's first block, when one shows. [`NotesShift`] is how
//! far a bounce and a fraction of a pixel draw the notes from their places, and [`TextColumn`] the part of the app area
//! the text is laid out in.

mod block_layout;
mod composing;
mod estimate;
mod misspelled_underline;
mod note_date;
mod note_separator_look;
mod notes_shift;
mod share_of_alpha;
mod text_column;
mod theme;
mod type_settings;
mod viewport;

pub use block_layout::{BlockLayout, lay_out_block};
pub use composing::{
    ComposingText, ComposingUnderline, composing_underlines, draw_composing_underlines,
};
pub use estimate::{NoteContents, estimated_note_height};
pub use note_date::{
    NoteDateLayout, NoteDatePaint, draw_note_dates, drawn_note_date_at, drawn_note_date_rect,
    lay_out_note_date, note_date_label,
};
pub use note_separator_look::NoteSeparatorLook;
pub use notes_shift::NotesShift;
pub use text_column::{TextColumn, TextColumnSides};
pub use theme::{
    COMPOSING_UNDERLINES, ComposingUnderlineSizes, DEFAULT_SIDE_MARGIN, DEFAULT_TEXT_SIZE,
    DEFAULT_TEXT_WIDTH, FOUND_WORD_OVERHANG, INFO_SIDEBAR_WIDTHS, KindTypography,
    LEAST_NOTE_SEPARATOR_WIDTH, LEAST_TEXT_COLUMN_WIDTH, LEAST_WINDOW_HEIGHT,
    NEW_NOTE_CONTROL_HEIGHT, NEW_NOTE_PULL, NOTE_VIEW_MARGINS, NOTES_SIDEBAR_WIDTHS, NewNotePull,
    SidebarWidths, Theme, Typography,
};
pub use type_settings::{NoteDateTypeSettings, TextLayoutEnvironment, TypeSettings};
pub use viewport::{
    DrawnViewport, FoundWordDrawn, ViewportContents, ViewportPicture, ViewportSelection,
    caret_rect_in_viewport, caret_rect_where_laid_out, draw_caret, draw_paper, draw_viewport,
    draw_viewport_with_moved_blocks, glyph_run_label, screen_y_anywhere,
};
