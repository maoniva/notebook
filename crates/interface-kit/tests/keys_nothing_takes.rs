use std::cell::Cell;

use host_contract::{App, EventOutcome, Haptics};
use interface_kit::{KitApp, Role, View, column, leaf};

use crate::view_tree::logged_app::{
    Log, Logged, Model, Values, letter, log_view, press_key, started,
    started_keeping_the_last_frame_when,
};
use crate::view_tree::{frame_at, sized};
use crate::views_follower::{ViewsFollower, forget_views_seen, views_seen_count};

thread_local! {
    static LABELS_READ: Cell<usize> = const { Cell::new(0) };
}

fn counted_label(_: &Log) -> String {
    LABELS_READ.set(LABELS_READ.get() + 1);
    "Notes".to_owned()
}

fn follower_in_a_focused_text_area(values: &Values) -> View<Logged> {
    column((
        column((leaf("views follower", ViewsFollower),))
            .named("text area")
            .describe(Role::TextArea, values.log.map(counted_label))
            .focused_at_start()
            .style(sized(100.0, 60.0)),
        log_view(values),
    ))
}

fn started_with_the_follower() -> KitApp<Model, Values, Logged> {
    let app = started(follower_in_a_focused_text_area, Haptics::NotPlayed);
    forget_views_seen();
    LABELS_READ.set(0);
    app
}

#[test]
fn a_key_that_nothing_takes_works_out_no_view_s_label() {
    let mut app = started_with_the_follower();

    let outcome = press_key(&mut app, 10, letter("x"));
    app.draw_frame(frame_at(16));

    assert_eq!((outcome, LABELS_READ.get()), (EventOutcome::Ignored, 0));
}

#[test]
fn a_key_that_nothing_takes_tells_the_views_followers_nothing() {
    let mut app = started_with_the_follower();

    press_key(&mut app, 10, letter("x"));

    assert_eq!(views_seen_count(), 0);
}

#[test]
fn a_key_the_app_takes_tells_the_views_followers_of_the_views() {
    let mut app = started_with_the_follower();

    press_key(&mut app, 10, letter("n"));

    assert_ne!(views_seen_count(), 0);
}

#[test]
fn a_kept_frame_handed_out_again_copies_no_item() {
    let mut app = started_keeping_the_last_frame_when(log_view, Haptics::NotPlayed, |_| true);

    let first = app.draw_frame(frame_at(16)).display_list;
    let second = app.draw_frame(frame_at(32)).display_list;

    assert_eq!(first.items().as_ptr(), second.items().as_ptr());
}
