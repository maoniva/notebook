//! Turns blocks into display lists, with the notebook view's theme and typography, and estimated note heights. It
//! owns the text layout environment, with the type settings a typography is made from.
//!
//! [`lay_out_block`] lays a block out in a text layout environment, and [`draw_viewport`] draws what a
//! [`NotebookView`](notebook_view::NotebookView)'s viewport shows: the blocks at their block tops and the note
//! separators, over the paper, with the selection behind the text it covers, and
//! [`draw_viewport_with_moved_blocks`] with some blocks drawn away from their places, as a list drag draws them. [`caret_rect_in_viewport`] and [`draw_caret`] place the caret over it,
//! [`caret_rect_where_laid_out`] places it beyond the viewport too, and
//! [`draw_composing_underlines`] underlines composing text. [`lay_out_note_date`] and [`draw_note_dates`] do the same
//! for the note date above a note's first block, when one shows. Both draw a viewport as [`DrawnPart`]s, each whole, and
//! [`drawn_stretch_of_whole_parts`] is the stretch of the notes they are all of.

mod block_layout;
mod composing;
mod drawn_part;
mod estimate;
mod note_date;
mod note_separator_look;
mod share_of_alpha;
mod theme;
mod type_settings;
mod viewport;

pub use block_layout::{BlockLayout, lay_out_block};
pub use composing::{
    ComposingText, ComposingUnderline, composing_underlines, draw_composing_underlines,
};
pub use drawn_part::{DrawnPart, DrawnPartKind, DrawnStretch};
pub use estimate::{NoteContents, estimated_note_height};
pub use note_date::{
    NoteDateLayout, NoteDatePaint, draw_note_dates, drawn_note_date_at, drawn_note_date_rect,
    lay_out_note_date, note_date_label,
};
pub use note_separator_look::NoteSeparatorLook;
pub use theme::{
    APPEARANCE_PREVIEW_ROOM_ABOVE, APPEARANCE_PREVIEW_SHARE_OF_HEIGHT, COMPOSING_UNDERLINES,
    ComposingUnderlineSizes, DEFAULT_TEXT_SIZE, DEFAULT_TEXT_WIDTH, FOUND_WORD_OVERHANG,
    INFO_SIDEBAR_WIDTHS, KindTypography, LEAST_NOTE_SEPARATOR_WIDTH, LEAST_TEXT_COLUMN_WIDTH,
    LEAST_WINDOW_HEIGHT, NEW_NOTE_CONTROL_HEIGHT, NEW_NOTE_PULL, NOTE_VIEW_MARGINS,
    NOTES_SIDEBAR_WIDTHS, NewNotePull, SIDE_MARGIN, SidebarWidths, Theme, Typography,
};
pub use type_settings::{NoteDateTypeSettings, TextLayoutEnvironment, TypeSettings};
pub use viewport::{
    DrawnViewport, FoundWordDrawn, ViewportContents, ViewportPicture, ViewportSelection,
    caret_rect_in_viewport, caret_rect_where_laid_out, draw_caret, draw_paper, draw_viewport,
    draw_viewport_with_moved_blocks, drawn_stretch_of_block, drawn_stretch_of_whole_parts,
    glyph_run_label, screen_y_anywhere,
};
