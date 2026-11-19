//! Turns blocks into display lists.
//!
//! [`lay_out_block`] lays a block out in a text layout environment, and [`draw_viewport`] draws what a
//! [`NotebookView`](notebook_view::NotebookView)'s viewport shows: the blocks at their block tops and the note
//! separators, over the paper.

mod block_layout;
mod viewport;

pub use block_layout::{
    BLOCK_SPACING, BlockLayout, INDENT_STEP, estimated_note_height, lay_out_block,
};
pub use viewport::{Theme, ViewportPicture, draw_paper, draw_viewport};
