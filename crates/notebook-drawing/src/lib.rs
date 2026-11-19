//! Turns blocks into display lists.
//!
//! [`lay_out_block`] lays a block out in a text layout environment, and [`draw_viewport`] draws what a
//! [`NotebookView`](notebook_view::NotebookView)'s viewport shows: the blocks at their block tops and the note
//! separators, over the paper.

mod block_layout;
mod estimate;
mod list_numbering;
mod theme;
mod viewport;

pub use block_layout::{BlockLayout, lay_out_block};
pub use estimate::{NoteContents, estimated_note_height};
pub use list_numbering::ListNumbering;
pub use theme::{KindTypography, Theme, Typography};
pub use viewport::{ViewportPicture, draw_paper, draw_viewport};
