use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{App, EventOutcome, Haptics, HostEventKind, HostRequest, PointerPhase};
use interface_kit::{DrawContext, KitApp, View, column};

use crate::support::mouse;
use crate::view_tree::logged_app::{
    Log, Logged, Model, Values, letter, press_key, started, started_keeping_the_last_frame_when,
};
use crate::view_tree::{at, frame_at, sized};

fn draw_a_mark_once_logged(log: &Log, _: &DrawContext, display_list: &mut DisplayList) {
    if !log.is_empty() {
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(1.0, 1.0)),
            colour: Colour::opaque(200, 0, 0),
        });
    }
}

fn log_drawn(values: &Values) -> View<Logged> {
    column(())
        .named("log drawn")
        .style(sized(10.0, 10.0))
        .draw_from(values.log, draw_a_mark_once_logged)
}

fn log_read_by_no_view(_: &Values) -> View<Logged> {
    column(()).named("root")
}

fn requests_of(app: &mut KitApp<Model, Values, Logged>) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
}

fn requests_after_logging(root: fn(&Values) -> View<Logged>) -> Vec<HostRequest> {
    let mut app = started(root, Haptics::NotPlayed);
    let _requests_of_the_start = requests_of(&mut app);

    press_key(&mut app, 10, letter("n"));

    requests_of(&mut app)
}

#[test]
fn a_changed_value_that_no_view_reads_asks_for_no_frame() {
    assert_eq!(requests_after_logging(log_read_by_no_view), Vec::new());
}

#[test]
fn a_changed_value_that_a_view_reads_asks_for_a_frame() {
    assert_eq!(requests_after_logging(log_drawn), vec![HostRequest::Frame]);
}

const fn kept_at_one_entry(model: &Model) -> bool {
    model.log.len() == 1
}

#[test]
fn the_last_frame_is_handed_out_again_while_the_app_keeps_it() {
    let mut app =
        started_keeping_the_last_frame_when(log_drawn, Haptics::NotPlayed, kept_at_one_entry);
    let first = app.draw_frame(frame_at(10));

    press_key(&mut app, 20, letter("n"));
    let kept = app.draw_frame(frame_at(30));
    press_key(&mut app, 40, letter("n"));
    let drawn = app.draw_frame(frame_at(50));

    assert_eq!(kept, first);
    assert_ne!(drawn, first);
}

#[test]
fn an_event_that_no_view_takes_is_ignored() {
    let mut app = started(log_read_by_no_view, Haptics::NotPlayed);

    let outcome = app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Move, 50.0, 50.0)),
    ));

    assert_eq!(outcome, EventOutcome::Ignored);
}
