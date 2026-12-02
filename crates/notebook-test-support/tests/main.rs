//! Tests of `notebook-test-support` through its public interface, and every script in `scripts/`.

mod generate_library;
mod generated_runs;
mod measuring_refusals;
mod other_hosts;
mod pushing_more_than_one_push_holds;
mod reading_while_scrolling;
mod recipes;
mod runner;
mod saving_while_a_pull_is_applied;
mod scratch_folders;
mod small_library;
mod support;
mod unknown_options;

mod scripts {
    include!(concat!(env!("OUT_DIR"), "/scripts.rs"));
}
