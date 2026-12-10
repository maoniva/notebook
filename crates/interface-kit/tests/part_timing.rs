use std::time::Duration;

use host_contract::{App, Haptics, HostEventKind, KeyEvent, KeyState, Modifiers};
use interface_kit::{KitApp, View, column};
use part_timing::{
    TimedPart, part_timing_clock_counting_reads, set_part_timing_clock, take_timed_parts,
};

use crate::text_field_views::{self, press, type_into_focused};
use crate::view_tree::logged_app::{
    Log, Logged, Model, Values, letter, log_view, logged, press_key, started,
    started_keeping_the_last_frame_when,
};
use crate::view_tree::{at, frame_at, sized};

const fn part(name: &'static str, inside: Option<&'static str>, millis: u64) -> TimedPart {
    TimedPart {
        name,
        inside,
        took: Duration::from_millis(millis),
    }
}

fn drain<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static>(app: &mut KitApp<M, V, A>) {
    app.drain_requests(&mut Vec::new());
}

fn started_on_the_fixed_clock(root: fn(&Values) -> View<Logged>) -> KitApp<Model, Values, Logged> {
    let app = started(root, Haptics::NotPlayed);
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_of_the_start = take_timed_parts();
    app
}

#[test]
fn a_key_s_frame_is_timed_part_by_part_with_each_stamp_of_the_values_apart() {
    let mut app = started_on_the_fixed_clock(log_view);

    press_key(&mut app, 10, letter("n"));
    drain(&mut app);
    app.draw_frame(frame_at(20));
    drain(&mut app);

    assert_eq!(logged(&app), "App");
    assert_eq!(
        take_timed_parts(),
        [
            part("apply_key", None, 13),
            part("route_event", Some("apply_key"), 1),
            part("tell_followers_of_views", Some("apply_key"), 1),
            part("stamp_values", Some("apply_key"), 1),
            part("stamp_values", Some("apply_key"), 1),
            part("show_focus", Some("apply_key"), 1),
            part("check_reads_changed", Some("apply_key"), 1),
            part("drain_requests", None, 1),
            part("advance_leaves_and_scrollers", None, 5),
            part("advance_leaves", Some("advance_leaves_and_scrollers"), 1),
            part("advance_scrollers", Some("advance_leaves_and_scrollers"), 1),
            part("stamp_values", None, 1),
            part("layout", None, 3),
            part("view_tree_update", Some("layout"), 1),
            part("start_focus", None, 1),
            part("follow_text_input", None, 1),
            part("tell_views_followers_and_end_stale_focus_wait", None, 1),
            part("show_focus", None, 1),
            part("display_list", None, 1),
            part("gather_drawn_again", None, 1),
            part("check_frame", None, 1),
            part("want_frame_unless_still", None, 1),
            part("keep_frame_copy", None, 1),
            part("drain_requests", None, 1),
        ]
    );
}

const fn widened_by_the_log(log: &Log) -> interface_kit::Style {
    sized(if log.is_empty() { 10.0 } else { 20.0 }, 10.0)
}

fn log_widening_a_view(values: &Values) -> View<Logged> {
    column((
        log_view(values),
        column(()).style_from(values.log, widened_by_the_log),
    ))
}

#[test]
fn a_key_that_changes_what_layout_reads_is_laid_out_inside_applying_the_key_and_again_in_its_frame()
{
    let mut app = started_on_the_fixed_clock(log_widening_a_view);

    press_key(&mut app, 10, letter("n"));
    app.draw_frame(frame_at(20));

    assert_eq!(logged(&app), "App");
    assert_eq!(
        take_timed_parts(),
        [
            part("apply_key", None, 19),
            part("route_event", Some("apply_key"), 1),
            part("tell_followers_of_views", Some("apply_key"), 1),
            part("stamp_values", Some("apply_key"), 1),
            part("stamp_values", Some("apply_key"), 1),
            part("show_focus", Some("apply_key"), 1),
            part("check_reads_changed", Some("apply_key"), 1),
            part("layout", Some("apply_key"), 3),
            part("view_tree_update", Some("layout"), 1),
            part("start_focus", Some("apply_key"), 1),
            part("advance_leaves_and_scrollers", None, 5),
            part("advance_leaves", Some("advance_leaves_and_scrollers"), 1),
            part("advance_scrollers", Some("advance_leaves_and_scrollers"), 1),
            part("stamp_values", None, 1),
            part("layout", None, 3),
            part("view_tree_update", Some("layout"), 1),
            part("start_focus", None, 1),
            part("follow_text_input", None, 1),
            part("tell_views_followers_and_end_stale_focus_wait", None, 1),
            part("show_focus", None, 1),
            part("display_list", None, 1),
            part("gather_drawn_again", None, 1),
            part("check_frame", None, 1),
            part("want_frame_unless_still", None, 1),
            part("keep_frame_copy", None, 1),
        ]
    );
}

#[test]
fn a_key_that_nothing_takes_is_routed_and_stamped_and_the_views_left_unread() {
    let mut app = started_on_the_fixed_clock(log_view);

    press_key(&mut app, 10, letter("x"));

    assert_eq!(
        take_timed_parts(),
        [
            part("apply_key", None, 5),
            part("route_event", Some("apply_key"), 1),
            part("stamp_values", Some("apply_key"), 1),
        ]
    );
}

#[test]
fn a_key_s_release_is_not_timed_as_applying_a_key() {
    let mut app = started_on_the_fixed_clock(log_view);

    app.handle_event(at(
        10,
        HostEventKind::Key(KeyEvent {
            key: letter("x"),
            state: KeyState::Released,
            repeat: false,
            modifiers: Modifiers::NONE,
            text: None,
        }),
    ));

    assert_eq!(take_timed_parts(), [part("stamp_values", None, 1)]);
}

#[test]
fn text_written_through_the_document_is_timed_where_the_requests_are_drained_apart_from_telling_the_host_of_it()
 {
    let mut app = text_field_views::started();
    press(&mut app, 10, 30.0, 14.0);
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_before_the_writing = take_timed_parts();

    type_into_focused(&mut app, "p");

    assert_eq!(
        take_timed_parts(),
        [
            part("drain_requests", None, 11),
            part("written_text_input", Some("drain_requests"), 7),
            part("stamp_values", Some("written_text_input"), 1),
            part("layout", Some("written_text_input"), 3),
            part("view_tree_update", Some("layout"), 1),
            part("text_input_changes", Some("drain_requests"), 1),
        ]
    );
}

const fn kept_once_logged(model: &Model) -> bool {
    !model.log.is_empty()
}

fn started_keeping_the_last_frame_once_logged(
    root: fn(&Values) -> View<Logged>,
) -> KitApp<Model, Values, Logged> {
    started_keeping_the_last_frame_when(root, Haptics::NotPlayed, kept_once_logged)
}

#[test]
fn a_kept_frame_is_timed_as_handed_out_after_the_frame_s_advance_and_stamp() {
    let mut app = started_keeping_the_last_frame_once_logged(log_view);
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_of_the_start = take_timed_parts();
    press_key(&mut app, 10, letter("n"));
    let _parts_of_the_key = take_timed_parts();

    app.draw_frame(frame_at(20));

    assert_eq!(
        take_timed_parts(),
        [
            part("advance_leaves_and_scrollers", None, 5),
            part("advance_leaves", Some("advance_leaves_and_scrollers"), 1),
            part("advance_scrollers", Some("advance_leaves_and_scrollers"), 1),
            part("stamp_values", None, 1),
            part("hand_out_kept_frame", None, 1),
        ]
    );
}
