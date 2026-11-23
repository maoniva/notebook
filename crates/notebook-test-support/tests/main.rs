//! Tests of `notebook-test-support` through its public interface, and every script in `scripts/`.

mod generate_library;
mod generated_runs;
mod other_hosts;
mod reading_while_scrolling;
mod recipes;
mod runner;
mod saving_while_a_pull_is_applied;
mod scratch_folders;
mod small_library;
mod support;

mod scripts {
    include!(concat!(env!("OUT_DIR"), "/scripts.rs"));
}
