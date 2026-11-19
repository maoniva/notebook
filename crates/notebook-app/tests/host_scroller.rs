use geometry::Size;
use host_contract::{EventOutcome, HostRequest, ScrollReason, ScrollerMotion};
use host_test::ios_state;

use crate::support::{WINDOW, glyph_run_tops, open_small_library, open_small_library_on, wheel};

fn scroller_moves(requests: &[HostRequest]) -> Vec<(f64, f64, ScrollReason)> {
    requests
        .iter()
        .filter_map(|request| match *request {
            HostRequest::SetScroller {
                extent,
                offset,
                reason,
            } => Some((extent, offset, reason)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_first_frame_jumps_the_scroller_to_the_viewport_offset() {
    let mut host = open_small_library_on(ios_state(WINDOW));
    host.take_requests();

    host.refresh();

    assert_eq!(
        scroller_moves(&host.take_requests()),
        [(4563.0, 4203.0, ScrollReason::Jump)]
    );
}

#[test]
fn moving_the_scroller_moves_the_viewport_offset_to_it() {
    let mut host = open_small_library_on(ios_state(WINDOW));
    host.refresh();

    let outcome = host.move_scroller(4047.0, ScrollerMotion::Dragging);
    let frame = host
        .refresh()
        .expect("moving the scroller asks for a frame");

    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(
        glyph_run_tops(frame),
        [-72.0, 14.0, 100.0, 160.0, 272.0, 332.0]
    );
}

#[test]
fn a_move_the_scroller_made_is_not_sent_back_to_it() {
    let mut host = open_small_library_on(ios_state(WINDOW));
    host.refresh();
    host.take_requests();

    host.move_scroller(4047.0, ScrollerMotion::Decelerating);
    host.refresh();

    assert_eq!(scroller_moves(&host.take_requests()), []);
}

#[test]
fn a_scroller_bouncing_past_the_end_leaves_the_viewport_at_the_end() {
    let mut host = open_small_library_on(ios_state(WINDOW));
    host.refresh();
    host.take_requests();

    host.move_scroller(4263.0, ScrollerMotion::Decelerating);

    assert_eq!(host.refresh(), None);
    assert_eq!(scroller_moves(&host.take_requests()), []);
    assert_eq!(
        glyph_run_tops(host.force_frame()),
        [-56.0, 4.0, 116.0, 176.0, 210.0]
    );
}

#[test]
fn heights_found_above_the_viewport_move_the_scroller_to_keep_the_anchor() {
    let mut host = open_small_library_on(ios_state(WINDOW));
    host.refresh();
    host.take_requests();
    let mut offset = 4203.0;
    let mut moves = Vec::new();

    for _ in 0..20 {
        offset -= 234.0;
        host.move_scroller(offset, ScrollerMotion::Decelerating);
        host.refresh();
        let told = scroller_moves(&host.take_requests());
        if let Some(&(_, told_offset, _)) = told.last() {
            offset = told_offset;
        }
        moves.extend(told);
    }

    assert_eq!(
        moves,
        [
            (4407.0, 3345.0, ScrollReason::KeepAnchor),
            (4277.0, 875.0, ScrollReason::KeepAnchor)
        ]
    );
    assert_eq!(glyph_run_tops(host.force_frame()), [64.0, 98.0, 184.0]);
}

#[test]
fn a_host_that_owns_no_scroller_is_sent_no_scroller_moves() {
    let mut host = open_small_library(WINDOW);
    host.refresh();
    host.send_scroll(wheel(-6.0));
    host.refresh();

    assert_eq!(scroller_moves(&host.take_requests()), []);
}

#[test]
fn a_change_during_a_bounce_keeps_the_scroller_where_it_bounces() {
    let mut host = open_small_library_on(ios_state(WINDOW));
    host.refresh();
    host.move_scroller(4263.0, ScrollerMotion::Decelerating);
    host.take_requests();

    host.set_state(ios_state(Size::new(720.0, 360.0)));
    host.refresh();

    assert_eq!(
        scroller_moves(&host.take_requests()),
        [(3653.0, 3353.0, ScrollReason::KeepAnchor)]
    );
}
