//! Tests of `notebook-test-support` through its public interface, and every script in `scripts/`.

mod a_note_left_with_no_block;
mod an_edit_pushed_against_a_tombstone;
mod display_list_reading;
mod focus_ring_drawn;
mod generate_library;
mod generated_runs;
mod how_a_round_ended;
mod measuring_refusals;
mod other_hosts;
mod pushing_against_a_copy_that_cannot_be_read;
mod pushing_more_than_one_push_holds;
mod pushing_records_past_the_size_limits;
mod reading_while_scrolling;
mod recipes;
mod records_against_frame;
mod rules_of_the_rounds;
mod runner;
mod saving_while_a_pull_is_applied;
mod scratch_folders;
mod small_library;
mod stored_images;
mod support;
mod unknown_options;

mod scripts {
    include!(concat!(env!("OUT_DIR"), "/scripts.rs"));
}
