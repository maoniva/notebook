use std::time::Duration;

use geometry::{Point, Rect, Scale, Size};
use host_contract::{
    EventOutcome, HostRequest, PointerEvent, PointerId, PointerKind, PointerPhase, WindowGrowth,
    WindowGrowthMotion,
};
use interface_kit::{OpenSidebars, SidePanelsRoom, SidebarSide};

use crate::side_panels_under_test::{
    BOTH_OPEN, LEFT_CONTENT, LEFT_OPEN, MIDDLE_CONTENT, NONE_OPEN, RIGHT_CONTENT, at, closed_in,
    panels_in, room,
};
use crate::support::{mouse, pointer};
use crate::view_tree::drawn_fills;

const fn rect(x: f32, width: f32) -> Rect {
    Rect::new(Point::new(x, 0.0), Size::new(width, 800.0))
}

const fn opening_growth(left: f32, right: f32) -> HostRequest {
    HostRequest::GrowWindow {
        left,
        right,
        motion: WindowGrowthMotion::Spring {
            response: Duration::from_millis(320),
            damping: 0.85,
        },
    }
}

#[test]
fn the_middle_part_is_centred_at_its_widest_with_both_sidebars_closed() {
    let sidebars = closed_in(1200.0, WindowGrowth::EitherSide);
    let places = sidebars.places();
    assert_eq!(places.middle, rect(256.0, 688.0));
    assert_eq!(places.left.shown, rect(0.0, 0.0));
    assert_eq!(
        sidebars.window_requests(),
        [HostRequest::SetMinimumWindowSize(Size::new(440.0, 360.0))]
    );
}

#[test]
fn a_middle_part_given_another_widest_is_placed_afresh_at_it() {
    let sidebars = closed_in(1200.0, WindowGrowth::EitherSide);
    sidebars.place.set_middle_widest(1000.0);
    assert_eq!(sidebars.places().middle, rect(100.0, 1000.0));
    sidebars.place.set_middle_widest(448.0);
    assert_eq!(sidebars.places().middle, rect(376.0, 448.0));
}

#[test]
fn a_middle_part_given_a_widest_past_its_room_fills_the_room_beside_an_open_sidebar() {
    let sidebars = panels_in(LEFT_OPEN, room(1200.0, WindowGrowth::EitherSide));
    sidebars.place.set_middle_widest(1248.0);
    assert_eq!(sidebars.places().middle, rect(250.0, 950.0));
}

#[test]
fn a_sidebar_with_room_beside_the_middle_part_slides_in_over_the_paper_and_moves_nothing() {
    let mut sidebars = closed_in(1200.0, WindowGrowth::EitherSide);
    sidebars.window_requests();
    sidebars.place.set_open(LEFT_OPEN, at(0));
    sidebars.advance(at(100));
    let part_way = sidebars.places();
    assert_eq!(
        (
            part_way.left.shown,
            part_way.left.content,
            part_way.left.progress
        ),
        (rect(0.0, 161.0), rect(-89.0, 250.0), 0.642_339_94)
    );
    assert_eq!(part_way.middle, rect(256.0, 688.0));
    assert!(sidebars.asks_for_frames_to_keep_moving());
    sidebars.advance(at(600));
    let open = sidebars.places();
    assert_eq!(
        (open.left.shown, open.left.progress, open.middle),
        (rect(0.0, 250.0), 1.0, rect(256.0, 688.0))
    );
    assert!(!sidebars.asks_for_frames_to_keep_moving());
    assert_eq!(
        sidebars.window_requests(),
        [HostRequest::SetMinimumWindowSize(Size::new(690.0, 360.0))]
    );
}

#[test]
fn a_sidebar_opened_after_a_still_while_starts_its_spring_then() {
    let mut sidebars = closed_in(1200.0, WindowGrowth::EitherSide);
    sidebars.advance(at(5_000));
    sidebars.place.set_open(LEFT_OPEN, at(5_000));
    assert_eq!(sidebars.places().left.shown, rect(0.0, 0.0));
    sidebars.advance(at(5_100));
    assert_eq!(sidebars.places().left.shown, rect(0.0, 161.0));
}

#[test]
fn a_sidebar_part_way_open_at_a_scale_of_2_is_shown_to_a_half_pixel() {
    let mut sidebars = panels_in(
        NONE_OPEN,
        SidePanelsRoom {
            scale: Scale(2.0),
            ..room(1200.0, WindowGrowth::EitherSide)
        },
    );
    sidebars.place.set_open(LEFT_OPEN, at(0));
    sidebars.advance(at(100));

    assert_eq!(sidebars.places().left.shown, rect(0.0, 160.5));
}

#[test]
fn a_sidebar_wholly_open_at_a_scale_of_1_25_keeps_its_width_rather_than_the_nearest_device_pixel() {
    let mut sidebars = panels_in(
        NONE_OPEN,
        SidePanelsRoom {
            scale: Scale(1.25),
            ..room(1200.0, WindowGrowth::EitherSide)
        },
    );
    sidebars.place.set_open(LEFT_OPEN, at(0));
    sidebars.advance(at(100));
    let part_way = sidebars.places().left.shown;
    sidebars.advance(at(5_000));

    assert_eq!(
        (part_way, sidebars.places().left.shown),
        (rect(0.0, 160.8), rect(0.0, 250.0))
    );
}

#[test]
fn a_sidebar_without_room_pushes_the_middle_part_and_asks_for_the_rest_on_its_own_side() {
    let mut sidebars = closed_in(900.0, WindowGrowth::EitherSide);
    assert_eq!(sidebars.places().middle, rect(106.0, 688.0));
    sidebars.window_requests();
    sidebars.place.set_open(LEFT_OPEN, at(0));
    assert_eq!(
        sidebars.window_requests(),
        [
            opening_growth(38.0, 0.0),
            HostRequest::SetMinimumWindowSize(Size::new(690.0, 360.0))
        ]
    );
    let set_a_width = sidebars
        .place
        .lay_out(room(938.0, WindowGrowth::EitherSide), at(10));
    assert!(!set_a_width);
    assert_eq!(sidebars.places().middle, rect(144.0, 688.0));
    sidebars.advance(at(100));
    assert_eq!(sidebars.places().middle, rect(161.0, 688.0));
    sidebars.advance(at(600));
    assert_eq!(sidebars.places().middle, rect(250.0, 688.0));
    assert!(!sidebars.asks_for_frames_to_keep_moving());
}

#[test]
fn a_host_that_grows_only_on_the_right_is_asked_for_the_room_there() {
    let mut sidebars = closed_in(900.0, WindowGrowth::RightSide);
    sidebars.window_requests();
    sidebars.place.set_open(LEFT_OPEN, at(0));
    assert_eq!(sidebars.window_requests()[0], opening_growth(0.0, 38.0));
    let set_a_width = sidebars
        .place
        .lay_out(room(938.0, WindowGrowth::RightSide), at(10));
    assert!(!set_a_width);
    sidebars.advance(at(600));
    assert_eq!(sidebars.places().middle, rect(250.0, 688.0));
}

#[test]
fn room_that_never_comes_narrows_the_middle_part_once_the_sidebar_settles() {
    let mut sidebars = closed_in(900.0, WindowGrowth::EitherSide);
    sidebars.place.set_open(LEFT_OPEN, at(0));
    sidebars.advance(at(200));
    assert_eq!(sidebars.places().middle, rect(212.0, 688.0));
    sidebars.advance(at(600));
    assert_eq!(sidebars.places().middle, rect(250.0, 650.0));
    assert!(!sidebars.asks_for_frames_to_keep_moving());
}

#[test]
fn on_a_host_that_cannot_grow_the_middle_part_narrows_as_the_sidebar_starts_to_open() {
    let sidebars = closed_in(900.0, WindowGrowth::Never);
    sidebars.window_requests();
    sidebars.place.set_open(LEFT_OPEN, at(0));
    assert_eq!(sidebars.places().middle, rect(250.0, 650.0));
    assert_eq!(
        sidebars.window_requests(),
        [HostRequest::SetMinimumWindowSize(Size::new(690.0, 360.0))]
    );
}

#[test]
fn a_closing_sidebar_moves_nothing() {
    let mut sidebars = closed_in(900.0, WindowGrowth::Never);
    sidebars.place.set_open(LEFT_OPEN, at(0));
    sidebars.place.set_open(OpenSidebars::default(), at(1000));
    sidebars.advance(at(2000));
    assert_eq!(sidebars.places().middle, rect(250.0, 650.0));
    assert_eq!(sidebars.places().left.shown, rect(0.0, 0.0));
}

#[test]
fn with_less_motion_a_sidebar_opens_at_once() {
    let sidebars = panels_in(
        NONE_OPEN,
        SidePanelsRoom {
            reduce_motion: true,
            ..room(1200.0, WindowGrowth::EitherSide)
        },
    );
    sidebars.place.set_open(LEFT_OPEN, at(0));
    assert_eq!(sidebars.places().left.shown, rect(0.0, 250.0));
    assert!(!sidebars.asks_for_frames_to_keep_moving());
}

#[test]
fn dragging_the_inner_edge_sets_the_width_within_its_range_and_pushes_the_middle_part() {
    let mut sidebars = panels_in(LEFT_OPEN, room(1200.0, WindowGrowth::EitherSide));
    sidebars.window_requests();
    let down = sidebars.pointer(mouse(PointerPhase::Down, 246.0, 300.0), 10);
    assert_eq!(down.outcome, EventOutcome::Handled);
    sidebars.pointer(mouse(PointerPhase::Move, 296.0, 310.0), 20);
    assert_eq!(sidebars.places().left.shown, rect(0.0, 300.0));
    assert_eq!(sidebars.places().middle, rect(300.0, 688.0));
    sidebars.pointer(mouse(PointerPhase::Move, 600.0, 310.0), 30);
    sidebars.pointer(mouse(PointerPhase::Up, 600.0, 310.0), 40);
    assert_eq!(sidebars.place.widths().left, 400.0);
    assert_eq!(sidebars.places().middle, rect(400.0, 688.0));
    assert_eq!(
        sidebars.window_requests(),
        [
            HostRequest::SetMinimumWindowSize(Size::new(740.0, 360.0)),
            HostRequest::SetMinimumWindowSize(Size::new(840.0, 360.0))
        ]
    );
}

#[test]
fn a_drag_ending_between_pixels_as_a_trackpad_s_can_sets_the_nearest_whole_width_the_sidebar_rests_at()
 {
    let mut sidebars = panels_in(LEFT_OPEN, room(1200.0, WindowGrowth::EitherSide));
    sidebars.pointer(mouse(PointerPhase::Down, 246.0, 300.0), 10);
    sidebars.pointer(mouse(PointerPhase::Move, 296.3, 310.0), 20);
    sidebars.pointer(mouse(PointerPhase::Up, 296.3, 310.0), 30);

    assert_eq!(
        (sidebars.place.widths().left, sidebars.places().left.shown),
        (300.0, rect(0.0, 300.0))
    );
}

#[test]
fn a_drag_with_nowhere_to_push_the_middle_part_asks_for_room_on_the_far_side() {
    let mut sidebars = panels_in(LEFT_OPEN, room(1000.0, WindowGrowth::EitherSide));
    assert_eq!(sidebars.places().middle, rect(250.0, 688.0));
    sidebars.window_requests();
    sidebars.pointer(mouse(PointerPhase::Down, 250.0, 300.0), 10);
    sidebars.pointer(mouse(PointerPhase::Move, 350.0, 300.0), 20);
    assert_eq!(sidebars.place.widths().left, 312.0);
    assert_eq!(
        sidebars.window_requests(),
        [
            HostRequest::GrowWindow {
                left: 0.0,
                right: 38.0,
                motion: WindowGrowthMotion::AtOnce
            },
            HostRequest::SetMinimumWindowSize(Size::new(752.0, 360.0))
        ]
    );
    let set_a_width = sidebars
        .place
        .lay_out(room(1038.0, WindowGrowth::EitherSide), at(30));
    assert!(set_a_width);
    assert_eq!(sidebars.place.widths().left, 350.0);
    assert_eq!(sidebars.places().middle, rect(350.0, 688.0));
}

#[test]
fn where_no_room_can_come_a_drag_narrows_the_middle_part_down_to_its_least() {
    let mut sidebars = panels_in(LEFT_OPEN, room(800.0, WindowGrowth::Never));
    assert_eq!(sidebars.places().middle, rect(250.0, 550.0));
    sidebars.pointer(mouse(PointerPhase::Down, 250.0, 300.0), 10);
    sidebars.pointer(mouse(PointerPhase::Move, 400.0, 300.0), 20);
    assert_eq!(sidebars.place.widths().left, 360.0);
    assert_eq!(sidebars.places().middle, rect(360.0, 440.0));
}

#[test]
fn a_closed_sidebar_s_edge_is_not_under_the_pointer_and_takes_no_press() {
    let mut sidebars = closed_in(1200.0, WindowGrowth::EitherSide);
    for x in [0.0, 5.0, 250.0, 970.0, 1195.0] {
        let moved = sidebars.pointer(mouse(PointerPhase::Move, x, 300.0), 5);
        let pressed = sidebars.pointer(mouse(PointerPhase::Down, x, 300.0), 10);
        assert_eq!(
            (moved.edges, pressed.edges, pressed.outcome),
            (vec![], vec![], EventOutcome::Ignored)
        );
    }
}

#[test]
fn an_open_sidebar_s_edge_lies_16_wide_across_its_inner_edge_the_whole_height() {
    let over_edge = |x, y| {
        let mut sidebars = panels_in(BOTH_OPEN, room(1200.0, WindowGrowth::EitherSide));
        sidebars
            .pointer(mouse(PointerPhase::Move, x, y), 10)
            .over_edge()
    };
    let left = [241.5, 242.0, 257.5, 258.0].map(|x| over_edge(x, 300.0));
    let right = [961.5, 962.0, 977.5, 978.0].map(|x| over_edge(x, 300.0));
    let across = [vec![], vec![true], vec![true], vec![]];
    assert_eq!((&left, &right), (&across, &across));
    assert_eq!(
        (over_edge(250.0, 0.0), over_edge(250.0, 799.5)),
        (vec![true], vec![true])
    );
}

#[test]
fn the_pointer_over_an_edge_is_over_it_until_it_leaves() {
    let mut sidebars = panels_in(LEFT_OPEN, room(1200.0, WindowGrowth::EitherSide));
    let over = sidebars.pointer(mouse(PointerPhase::Move, 250.0, 300.0), 10);
    let left = sidebars.pointer(mouse(PointerPhase::Leave, 270.0, 300.0), 20);
    assert_eq!(
        (over.over_edge(), over.outcome, left.over_edge()),
        (vec![true], EventOutcome::Ignored, vec![false])
    );
}

#[test]
fn a_finger_s_press_on_an_edge_drags_nothing() {
    let mut sidebars = panels_in(LEFT_OPEN, room(1200.0, WindowGrowth::EitherSide));
    sidebars.pointer(
        pointer(PointerKind::Finger, PointerPhase::Down, 250.0, 300.0),
        10,
    );
    sidebars.pointer(
        pointer(PointerKind::Finger, PointerPhase::Move, 300.0, 300.0),
        20,
    );
    assert_eq!(sidebars.place.widths().left, 250.0);
}

#[test]
fn only_a_move_that_drags_an_edge_to_another_width_says_it_set_one() {
    let mut sidebars = panels_in(LEFT_OPEN, room(1200.0, WindowGrowth::EitherSide));
    let set_a_width = [
        mouse(PointerPhase::Down, 250.0, 300.0),
        mouse(PointerPhase::Move, 300.0, 300.0),
        mouse(PointerPhase::Move, 300.0, 310.0),
        mouse(PointerPhase::Up, 300.0, 310.0),
    ]
    .map(|event| {
        let heard = sidebars.pointer(event, 10);
        heard.edges[0].set_a_width
    });
    assert_eq!(set_a_width, [false, true, false, false]);
}

#[test]
fn each_part_is_drawn_where_the_panels_say_it_lies_as_a_sidebar_opens() {
    let mut sidebars = closed_in(1200.0, WindowGrowth::EitherSide);
    sidebars.place.set_open(LEFT_OPEN, at(0));
    let part_way = drawn_fills(&sidebars.advance(at(100)));
    let open = drawn_fills(&sidebars.advance(at(600)));
    assert_eq!(
        (part_way, open),
        (
            vec![
                (LEFT_CONTENT, rect(-89.0, 250.0)),
                (MIDDLE_CONTENT, rect(256.0, 688.0)),
                (RIGHT_CONTENT, rect(1200.0, 230.0)),
            ],
            vec![
                (LEFT_CONTENT, rect(0.0, 250.0)),
                (MIDDLE_CONTENT, rect(256.0, 688.0)),
                (RIGHT_CONTENT, rect(1200.0, 230.0)),
            ],
        )
    );
}

#[test]
fn the_panels_put_back_to_a_moment_lie_and_ask_as_they_did_then() {
    let mut sidebars = closed_in(900.0, WindowGrowth::EitherSide);
    let before = sidebars.places();
    let moment = sidebars.place.moment();
    sidebars.place.set_open(LEFT_OPEN, at(0));
    sidebars.advance(at(100));
    sidebars.place.put_back(moment);
    assert_eq!(sidebars.places(), before);
    assert!(!sidebars.asks_for_frames_to_keep_moving());
    assert_eq!(
        sidebars.window_requests(),
        [HostRequest::SetMinimumWindowSize(Size::new(440.0, 360.0))]
    );
}

#[test]
fn the_buttons_sit_level_with_the_window_buttons_the_left_one_beside_them_and_the_right_one_as_far_in_as_they_are()
 {
    let sidebars = panels_in(
        NONE_OPEN,
        SidePanelsRoom {
            window_buttons: Some(Rect::new(Point::new(7.0, 6.0), Size::new(54.0, 16.0))),
            ..room(1200.0, WindowGrowth::EitherSide)
        },
    );
    assert_eq!(
        sidebars.place.button_place(SidebarSide::Left),
        Rect::new(Point::new(69.0, 1.0), Size::new(28.0, 26.0))
    );
    assert_eq!(
        sidebars.place.button_place(SidebarSide::Right),
        Rect::new(Point::new(1165.0, 1.0), Size::new(28.0, 26.0))
    );
}

#[test]
fn without_the_window_buttons_as_in_full_screen_the_buttons_go_back_to_the_corners() {
    let sidebars = closed_in(1200.0, WindowGrowth::EitherSide);
    let beside = SidePanelsRoom {
        window_buttons: Some(Rect::new(Point::new(7.0, 6.0), Size::new(54.0, 16.0))),
        ..room(1200.0, WindowGrowth::EitherSide)
    };
    assert!(!sidebars.place.lay_out(beside, at(0)));
    assert!(
        !sidebars
            .place
            .lay_out(room(1200.0, WindowGrowth::Never), at(10))
    );
    assert_eq!(
        [SidebarSide::Left, SidebarSide::Right].map(|side| sidebars.place.button_place(side)),
        [
            Rect::new(Point::new(12.0, 12.0), Size::new(28.0, 26.0)),
            Rect::new(Point::new(1160.0, 12.0), Size::new(28.0, 26.0)),
        ]
    );
}

#[test]
fn the_pointer_leaving_an_edge_while_it_drags_is_still_over_it() {
    let mut sidebars = panels_in(LEFT_OPEN, room(1200.0, WindowGrowth::EitherSide));
    sidebars.pointer(mouse(PointerPhase::Down, 250.0, 300.0), 10);
    let left = sidebars.pointer(mouse(PointerPhase::Leave, 1300.0, 300.0), 20);
    assert_eq!(
        (left.over_edge(), left.outcome),
        (vec![true], EventOutcome::Handled)
    );
}

#[test]
fn the_other_edge_s_events_leave_a_drag_alone() {
    let mut sidebars = panels_in(BOTH_OPEN, room(1400.0, WindowGrowth::EitherSide));
    sidebars.pointer(mouse(PointerPhase::Down, 250.0, 300.0), 10);
    let other_mouse = |phase, x| PointerEvent {
        pointer: PointerId(1),
        ..mouse(phase, x, 300.0)
    };
    let over = sidebars.pointer(other_mouse(PointerPhase::Move, 1170.0), 20);
    let left = sidebars.pointer(other_mouse(PointerPhase::Leave, 1180.0), 30);
    assert_eq!(
        (
            over.over_edge(),
            left.over_edge(),
            sidebars.place.widths().left
        ),
        (vec![false], vec![false], 250.0)
    );
}

#[test]
fn the_paper_behind_a_sidebar_s_button_lies_in_the_sidebar_open_in_full_however_far_it_is_open() {
    let paper = |x: f32, width: f32| Rect::new(Point::new(x, 12.0), Size::new(width, 26.0));
    let shut = closed_in(1200.0, WindowGrowth::EitherSide);
    let open = panels_in(BOTH_OPEN, room(1200.0, WindowGrowth::EitherSide));
    for sidebars in [shut, open] {
        assert_eq!(
            sidebars.place.paper_behind_button(SidebarSide::Left),
            paper(12.0, 28.0)
        );
        assert_eq!(
            sidebars.place.paper_behind_button(SidebarSide::Right),
            paper(190.0, 28.0)
        );
    }
}
