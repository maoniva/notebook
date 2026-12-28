//! The merge rules of sync (`docs/design/sync.md`, "Merge rules"): pure functions from the copy last agreed with the
//! server, this device's copy and the server's copy to one result, the same on every device and every run.
//!
//! A plain field takes the side that changed it, and the server's copy when both did ([`merge_notebook`]). A block's
//! text merges three ways, one edit from each side, and keeps both versions when the edits overlap or when the places
//! a smallest character diff of either change could lie overlap; its formats merge for each character
//! ([`merge_block`]). A note's modified time is the later one and an edit wins against a move to Recently Deleted
//! ([`merge_note`]). Two notebooks of one name have the later numbered ([`unique_notebook_names`]), and two blocks at
//! one order key have the smaller id keep it ([`order_key_clash`]). The synced settings of the library or of a notebook
//! merge entry by entry, the later change winning, with no base ([`merge_synced_settings`]), and the ignored words of
//! both sides are kept ([`merge_ignored_words`]). Only `notebook-sync` uses this crate.
#![warn(unnameable_types)]

mod block_text;
mod blocks;
mod ignored_words;
mod notebooks;
mod notes;
mod order_keys;
mod plain_fields;
mod synced_settings;

pub use blocks::{BlockMerge, block_kept_beside, merge_block};
pub use ignored_words::merge_ignored_words;
pub use notebooks::{NamedNotebook, NotebookFields, merge_notebook, unique_notebook_names};
pub use notes::{NoteFields, merge_note, moved_to_recently_deleted};
pub use order_keys::{MovedBlock, order_key_clash};
pub use synced_settings::merge_synced_settings;
