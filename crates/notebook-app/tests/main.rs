//! Tests of `notebook-app` through its public interface, run on the test host against generated libraries.
//!
//! What a person sees and does is tested by the scripts in `notebook-test-support`; these are the tests a script
//! cannot write.

mod derived_values;
mod describing;
mod drawing;
mod drift_log;
mod launch_time;
mod library_file;
mod loading;
mod menu_bar;
#[cfg(feature = "part-timing")]
mod part_timing;
mod program_words;
mod selection;
mod setting_defaults;
mod settings_pane_segmented_controls;
mod settings_pane_tick;
mod sidebar_edges;
mod stamping;
mod starter_library;
mod support;
mod text_input;
mod value_stamps;
mod warm_up;
