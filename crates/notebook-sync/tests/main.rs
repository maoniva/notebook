//! Tests of `notebook-sync` through its public interface: payloads and record names as values, and its file part,
//! its part work and the receipt of a remote change on real library files; and its rounds, stepped by the
//! multi-device harness of `notebook-test-support` against the in-memory server.

mod a_note_left_with_no_block;
mod an_edit_pushed_against_a_tombstone;
mod another_device;
mod answered_by;
mod applying_a_slice;
mod deleting_for_good;
mod how_a_round_ended;
mod ignored_words_between_devices;
mod joining;
mod notes;
mod opened_library;
mod part_work_on_a_file;
mod payloads;
mod pushing_against_a_copy_that_cannot_be_read;
mod pushing_records_past_the_size_limits;
mod record_names;
mod rules_of_the_rounds;
mod setting_of_text_between_devices;
mod settings_between_devices;
mod starting_over_before_the_first_push;
mod support;
mod sync_file_part;
mod two_devices;
