//! Turns blocks into display lists, with the notebook view's theme and typography, estimated note heights and list
//! numbering.
//!
//! [`lay_out_block`] lays a block out in a text layout environment, and [`draw_viewport`] draws what a
//! [`NotebookView`](notebook_view::NotebookView)'s viewport shows: the blocks at their block tops and the note
//! separators, over the paper, with the selection behind the text it covers, and
//! [`draw_viewport_with_moved_blocks`] with some blocks drawn away from their places, as a list drag draws them. [`caret_rect_in_viewport`] and [`draw_caret`] place the caret over it,
//! [`caret_rect_where_laid_out`] places it beyond the viewport too, and
//! [`draw_composing_underlines`] underlines composing text.

mod block_layout;
mod composing;
mod estimate;
mod list_numbering;
mod theme;
mod viewport;

pub use block_layout::{BlockLayout, lay_out_block};
pub use composing::{
    ComposingText, ComposingUnderline, composing_underlines, draw_composing_underlines,
};
pub use estimate::{NoteContents, estimated_note_height};
pub use list_numbering::ListNumbering;
pub use theme::{
    COMPOSING_UNDERLINES, ComposingUnderlineSizes, DEFAULT_TEXT_SIZE, KindTypography,
    LONGEST_TEXT_WIDTH, NEW_NOTE_CONTROL_ROOM, NEW_NOTE_PULL, NOTE_VIEW_MARGINS, NewNotePull,
    SIDE_MARGIN, TEXT_SIZES, Theme, Typography,
};
pub use viewport::{
    ViewportContents, ViewportPicture, ViewportSelection, caret_rect_in_viewport,
    caret_rect_where_laid_out, draw_caret, draw_paper, draw_viewport,
    draw_viewport_with_moved_blocks,
};
