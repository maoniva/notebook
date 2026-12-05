//! Tests of `notebook-store-sqlite` through its public interface: requests to the storage thread, answered on real
//! SQLite.

mod block_writing_statements;
mod change_queue;
mod checkpoints;
mod choices;
mod deleted_notes;
mod failing_statements;
mod file_parts;
mod library_file;
mod list_numbering_above;
mod messages;
mod note_order;
mod note_preview;
mod notebooks;
mod reading_a_note;
mod reading_and_writing;
mod reading_around_a_place;
mod rebuilding;
mod remote_change;
mod saved_heights;
mod search;
mod sidebars;
mod support;
mod text_size;
mod upgrading;
mod window_place;
