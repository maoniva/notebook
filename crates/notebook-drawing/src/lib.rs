//! Turns blocks into display lists.
//!
//! [`lay_out_block`] lays a block out in a text layout environment, and [`draw_viewport`] draws what a
//! [`NotebookView`](notebook_view::NotebookView)'s viewport shows: the blocks at their block tops and the note
//! separators, over the paper, with the selection behind the text it covers. [`caret_rect_in_viewport`] and [`draw_caret`] place the caret over it.

mod block_layout;
mod estimate;
mod list_numbering;
mod theme;
mod viewport;

pub use block_layout::{BlockLayout, lay_out_block};
pub use estimate::{NoteContents, estimated_note_height};
pub use list_numbering::ListNumbering;
pub use theme::{KindTypography, NOTE_VIEW_MARGINS, Theme, Typography};
pub use viewport::{
    ViewportPicture, ViewportSelection, caret_rect_in_viewport, draw_caret, draw_paper,
    draw_viewport,
};
