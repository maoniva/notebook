use std::time::Duration;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{HostTime, PointerKind, PointerPhase};
use interface_kit::{OpenSidebars, SidebarStrip, StripResponse, StripRoom, Theme};

use crate::support::pointer;

const NOTES_OPEN: OpenSidebars = OpenSidebars {
    left: true,
    right: false,
};

const INFO_OPEN: OpenSidebars = OpenSidebars {
    left: false,
    right: true,
};

const NONE_OPEN: OpenSidebars = OpenSidebars {
    left: false,
    right: false,
};

const fn at(millis: u64) -> HostTime {
    HostTime(Duration::from_millis(millis))
}

const fn room(width: f32) -> StripRoom {
    StripRoom {
        area: Size::new(width, 800.0),
        covered_top: 0.0,
        reduce_motion: false,
    }
}

const fn rect(x: f32, width: f32) -> Rect {
    Rect::new(Point::new(x, 0.0), Size::new(width, 800.0))
}

const fn strip() -> SidebarStrip {
    SidebarStrip::new(room(400.0), at(0))
}

fn finger(strip: &mut SidebarStrip, phase: PointerPhase, x: f32, millis: u64) -> StripResponse {
    let event = pointer(PointerKind::Finger, phase, x, 300.0);
    strip.handle_finger(&event, true, at(millis))
}

fn offset_at(strip: &mut SidebarStrip, millis: u64) -> f32 {
    strip.advance(at(millis));
    (strip.offset() * 100.0).round() / 100.0
}

#[test]
fn the_strip_starts_on_the_notebook_view_with_the_notes_sidebar_left_of_it_and_the_info_sidebar_right()
 {
    let places = strip().places();
    assert_eq!(places.left.content, rect(-400.0, 400.0));
    assert_eq!(places.left.shown, rect(0.0, 0.0));
    assert_eq!(places.middle, rect(0.0, 400.0));
    assert_eq!(places.right.content, rect(400.0, 240.0));
    assert_eq!(places.right.shown, rect(400.0, 0.0));
    assert_eq!((places.left.progress, places.right.progress), (0.0, 0.0));
}

#[test]
fn a_pan_starts_once_the_finger_moves_twelve_sideways_and_the_strip_follows_it_from_there() {
    let mut strip = strip();
    finger(&mut strip, PointerPhase::Down, 200.0, 0);
    let short = finger(&mut strip, PointerPhase::Move, 210.0, 10);
    let started = finger(&mut strip, PointerPhase::Move, 220.0, 20);
    assert_eq!((short.pan_started, started.pan_started), (false, true));
    assert_eq!(offset_at(&mut strip, 20), 0.0);
    finger(&mut strip, PointerPhase::Move, 320.0, 40);
    let places = strip.places();
    assert_eq!(places.left.shown, rect(0.0, 100.0));
    assert_eq!(places.middle, rect(100.0, 400.0));
    assert_eq!(places.left.progress, 0.25);
}

#[test]
fn a_slow_pan_let_go_goes_to_the_nearest_resting_place_on_the_spring() {
    let mut strip = strip();
    finger(&mut strip, PointerPhase::Down, 200.0, 0);
    finger(&mut strip, PointerPhase::Move, 220.0, 20);
    finger(&mut strip, PointerPhase::Move, 320.0, 40);
    finger(&mut strip, PointerPhase::Move, 320.0, 300);
    let up = finger(&mut strip, PointerPhase::Up, 320.0, 300);
    assert_eq!(up.settled_open, Some(NONE_OPEN));
    assert_eq!(offset_at(&mut strip, 350), 77.25);
    assert!(!strip.is_still());
    assert_eq!(offset_at(&mut strip, 1300), 0.0);
    assert!(strip.is_still());
}

#[test]
fn a_flick_goes_on_to_the_next_resting_place_at_the_fingers_speed() {
    let mut strip = strip();
    finger(&mut strip, PointerPhase::Down, 100.0, 0);
    finger(&mut strip, PointerPhase::Move, 120.0, 10);
    finger(&mut strip, PointerPhase::Move, 170.0, 30);
    finger(&mut strip, PointerPhase::Move, 230.0, 50);
    let up = finger(&mut strip, PointerPhase::Up, 230.0, 50);
    assert_eq!(up.settled_open, Some(NOTES_OPEN));
    assert_eq!(offset_at(&mut strip, 100), 236.97);
}

#[test]
fn a_flick_faster_than_the_spring_would_carry_the_strip_does_not_shoot_past_its_goal() {
    let mut strip = strip();
    finger(&mut strip, PointerPhase::Down, 100.0, 0);
    finger(&mut strip, PointerPhase::Move, 120.0, 10);
    finger(&mut strip, PointerPhase::Move, 130.0, 30);
    finger(&mut strip, PointerPhase::Move, 230.0, 40);
    finger(&mut strip, PointerPhase::Up, 230.0, 40);
    let offsets: Vec<f32> = [50, 60, 90, 150, 400]
        .into_iter()
        .map(|millis| offset_at(&mut strip, millis))
        .collect();
    assert_eq!(offsets, [194.58, 254.49, 348.29, 393.47, 400.0]);
}

#[test]
fn a_pan_from_the_notes_sidebar_goes_no_further_than_the_notebook_view() {
    let mut strip = strip();
    strip.set_open(NOTES_OPEN, at(0));
    assert_eq!(offset_at(&mut strip, 2000), 400.0);
    finger(&mut strip, PointerPhase::Down, 300.0, 2000);
    finger(&mut strip, PointerPhase::Move, 320.0, 2010);
    assert_eq!(offset_at(&mut strip, 2010), 400.0);
    finger(&mut strip, PointerPhase::Move, -300.0, 2100);
    assert_eq!(offset_at(&mut strip, 2100), 0.0);
}

#[test]
fn a_pan_from_the_info_sidebar_goes_no_further_than_the_notebook_view() {
    let mut strip = strip();
    strip.set_open(INFO_OPEN, at(0));
    assert_eq!(offset_at(&mut strip, 2000), -240.0);
    let places = strip.places();
    assert_eq!(places.right.shown, rect(160.0, 240.0));
    assert_eq!(places.middle, rect(-240.0, 400.0));
    assert_eq!(places.right.progress, 1.0);
    finger(&mut strip, PointerPhase::Down, 100.0, 2000);
    finger(&mut strip, PointerPhase::Move, 80.0, 2010);
    finger(&mut strip, PointerPhase::Move, 0.0, 2100);
    assert_eq!(offset_at(&mut strip, 2100), -240.0);
    finger(&mut strip, PointerPhase::Move, 500.0, 2200);
    assert_eq!(offset_at(&mut strip, 2200), 0.0);
}

#[test]
fn a_flick_against_the_end_of_its_reach_settles_there_from_rest() {
    let mut strip = strip();
    strip.set_open(INFO_OPEN, at(0));
    finger(&mut strip, PointerPhase::Down, 100.0, 2000);
    finger(&mut strip, PointerPhase::Move, 80.0, 2010);
    finger(&mut strip, PointerPhase::Move, 40.0, 2020);
    let up = finger(&mut strip, PointerPhase::Up, 40.0, 2020);
    assert_eq!(up.settled_open, Some(INFO_OPEN));
    assert_eq!(offset_at(&mut strip, 2030), -240.0);
    assert!(strip.is_still());
}

#[test]
fn a_touch_while_the_strip_settles_holds_it_and_a_lift_without_a_pan_lets_it_settle_on() {
    let mut strip = strip();
    strip.set_open(NOTES_OPEN, at(0));
    assert_eq!(offset_at(&mut strip, 50), 91.01);
    let down = finger(&mut strip, PointerPhase::Down, 200.0, 50);
    assert!(!down.taken);
    assert_eq!(offset_at(&mut strip, 200), 91.01);
    let up = finger(&mut strip, PointerPhase::Up, 200.0, 200);
    assert_eq!(up.settled_open, None);
    assert_eq!(offset_at(&mut strip, 250), 161.31);
    assert_eq!(offset_at(&mut strip, 2000), 400.0);
}

#[test]
fn a_touch_that_may_not_pan_moves_nothing_however_far_it_goes() {
    let mut strip = strip();
    let down = pointer(PointerKind::Finger, PointerPhase::Down, 200.0, 300.0);
    strip.handle_finger(&down, false, at(0));
    let moved = finger(&mut strip, PointerPhase::Move, 300.0, 20);
    assert_eq!(moved, StripResponse::default());
    assert_eq!(offset_at(&mut strip, 20), 0.0);
}

#[test]
fn a_touch_that_goes_up_and_down_first_is_never_a_pan() {
    let mut strip = strip();
    finger(&mut strip, PointerPhase::Down, 200.0, 0);
    let upright = pointer(PointerKind::Finger, PointerPhase::Move, 205.0, 320.0);
    strip.handle_finger(&upright, true, at(10));
    let moved = finger(&mut strip, PointerPhase::Move, 300.0, 20);
    assert!(!moved.pan_started);
    assert_eq!(offset_at(&mut strip, 20), 0.0);
}

#[test]
fn opening_a_sidebar_moves_the_strip_to_its_resting_place_on_the_spring() {
    let mut strip = strip();
    strip.set_open(INFO_OPEN, at(0));
    assert_eq!(offset_at(&mut strip, 50), -54.6);
    strip.set_open(NONE_OPEN, at(50));
    assert_eq!(offset_at(&mut strip, 2000), 0.0);
}

#[test]
fn jumping_to_a_sidebar_puts_the_strip_there_at_once() {
    let mut strip = strip();
    strip.jump_open(NOTES_OPEN, at(0));
    assert_eq!(offset_at(&mut strip, 0), 400.0);
    assert!(strip.is_still());
}

#[test]
fn a_new_width_puts_the_strip_at_its_resting_place_at_once() {
    let mut strip = strip();
    strip.set_open(INFO_OPEN, at(0));
    strip.lay_out(room(500.0), at(30));
    assert_eq!(offset_at(&mut strip, 30), -300.0);
    assert_eq!(strip.places().right.content, rect(200.0, 300.0));
}

#[test]
fn with_less_motion_a_sidebar_opens_at_once() {
    let mut strip = SidebarStrip::new(
        StripRoom {
            reduce_motion: true,
            ..room(400.0)
        },
        at(0),
    );
    strip.set_open(NOTES_OPEN, at(0));
    assert_eq!(offset_at(&mut strip, 0), 400.0);
}

#[test]
fn the_notes_sidebar_is_drawn_with_a_hairline_nine_in_from_its_right_edge_that_fades_in_below_the_covered_top()
 {
    let paper = Colour::opaque(250, 249, 246);
    let ink = Colour {
        alpha: 49,
        ..Colour::BLACK
    };
    let mut strip = SidebarStrip::new(
        StripRoom {
            covered_top: 47.0,
            ..room(400.0)
        },
        at(0),
    );
    strip.jump_open(NOTES_OPEN, at(0));
    let mut display_list = DisplayList::new();
    let theme = Theme {
        pane_border: ink,
        ..Theme::LIGHT
    };
    strip.draw(paper, &theme, &mut display_list);
    let fills: Vec<(Rect, u8)> = display_list
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::FillRect { rect, colour } => Some((*rect, colour.alpha)),
            _ => None,
        })
        .collect();
    let hairline = |y: f32, height: f32| Rect::new(Point::new(390.0, y), Size::new(1.0, height));
    assert_eq!(fills.len(), 50);
    assert_eq!(fills[0], (rect(0.0, 400.0), 255));
    assert_eq!(fills[1], (hairline(87.0, 1.0), 1));
    assert_eq!(fills[24], (hairline(110.0, 1.0), 24));
    assert_eq!(fills[48], (hairline(134.0, 1.0), 48));
    assert_eq!(fills[49], (hairline(135.0, 665.0), 49));
}

#[test]
fn the_info_sidebar_is_drawn_with_a_hairline_along_its_left_edge() {
    let mut strip = strip();
    strip.jump_open(INFO_OPEN, at(0));
    let mut display_list = DisplayList::new();
    let theme = Theme {
        pane_border: Colour::BLACK,
        ..Theme::LIGHT
    };
    strip.draw(Colour::WHITE, &theme, &mut display_list);
    assert_eq!(
        display_list.items(),
        [
            DisplayItem::FillRect {
                rect: rect(160.0, 240.0),
                colour: Colour::WHITE,
            },
            DisplayItem::FillRect {
                rect: rect(160.0, 1.0),
                colour: Colour::BLACK,
            },
        ]
    );
}
