//! Tests of `interface-kit` through its public interface.

mod adaptive_components;
mod animated_drags;
mod animated_springs;
mod asked_frames;
mod bar_button_plus;
mod bar_coming;
mod bar_items;
mod bar_motion;
mod bar_paste_control;
mod bar_reach;
mod bar_segments;
mod bar_views;
mod bar_views_scrolled;
mod calendar_keys;
#[cfg(feature = "part-timing")]
mod checked_frames;
mod continuous_corners;
mod covered_rows;
mod cut_text;
mod described_controls;
mod describing;
mod dialog_overlay;
mod drawn_words;
mod easing_numbers;
mod fading;
mod finger_on_field_text;
mod floating_control;
mod focus_at_start;
mod focus_request_with_raise;
mod focus_rings;
mod focused_with_window;
mod followed_focus_requests;
mod followed_text_field;
mod gesture_contests;
mod gesture_values;
mod gestures_around_rows;
mod gestures_beside_older_routing;
mod held_leaf_keys;
mod keyboard_focus;
mod keys_nothing_takes;
mod keys_of_views;
mod kit_scroller;
mod layers;
mod leaf_focus;
mod leaf_frames;
mod leaf_inside_focused_view;
mod leaf_platform_events;
mod leaf_pointer;
#[cfg(feature = "part-timing")]
mod left_out_branches;
mod lifted_rows;
mod list_drag_begun;
mod list_opening;
mod list_revealing;
mod list_rooms;
mod menu;
mod overlay_inside_an_overlay;
mod overlay_of_views_closing;
mod overlay_of_views_focus;
mod overlay_of_views_leaves;
mod overlay_of_views_text_input;
mod overlay_of_views_text_input_given_back;
mod overlays;
mod own_text_input;
mod panel_pulls;
mod panes;
#[cfg(feature = "part-timing")]
mod part_timing;
#[cfg(feature = "part-timing")]
mod plain_rows;
mod platform_alert;
mod platform_day_picker;
mod platform_menu;
mod platform_segmented_controls;
mod platform_sheet;
mod platform_view_slots;
mod platform_view_slots_in_sheet;
mod pointer_following;
mod resting_finger;
mod scrolled_list;
mod scrolled_views;
mod scrolling_to_focus;
mod scrolling_to_focus_by_cause;
mod scrolling_to_focus_in_sheet;
mod segmented_controls;
mod sheet_versions;
mod side_panels_under_test;
mod sidebar_swipe;
mod sidebars;
mod sliders;
mod still_views;
mod stores;
mod styled_views;
mod support;
mod text_field_edges;
mod text_field_views;
mod two_finger_gestures;
mod view_tree;
mod view_tree_keys;
mod views_by_key;
mod views_follower;
mod warming_up;
mod worker_wakes;

use std::panic::{AssertUnwindSafe, catch_unwind};

fn panic_message(run: impl FnOnce()) -> String {
    let payload = catch_unwind(AssertUnwindSafe(run)).expect_err("the run panics");
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|message| (*message).to_owned())
        })
        .expect("a panic carries its message as text")
}
