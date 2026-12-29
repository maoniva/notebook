//! Tests of `notebook-test-support` through its public interface, and every script in `scripts/`.

mod animation_frames;
mod display_list_reading;
mod driven_places;
mod focus_ring_drawn;
mod generate_library;
mod generated_runs;
mod generated_undo_runs;
mod layout_settings;
mod layout_settings_waits;
mod loading_around_an_untouched_note;
mod measuring_refusals;
mod menus_drawn_by_the_kit;
mod notebook_counts_meeting_a_remote_change;
mod notebook_switching;
mod other_hosts;
mod pushing_more_than_one_push_holds;
mod reading_the_sync_library;
mod reading_while_scrolling;
mod recipes;
mod records_against_frame;
mod runner;
mod saving_while_a_pull_is_applied;
mod scratch_folders;
mod setting_lines;
mod small_library;
mod stored_images;
mod strip_pan;
mod support;
mod unchanged_frames;
mod unknown_options;
mod unsaved_settings_meeting_a_remote_change;

mod scripts {
    include!(concat!(env!("OUT_DIR"), "/scripts.rs"));
}
