use std::time::Duration;

use geometry::{Insets, Point, Rect, Scale, Size, Vector};
use host_contract::{
    AppArea, Appearance, EditMenu, Haptics, HostAbilities, HostEvent, HostEventKind, HostRequest,
    HostState, HostTime, KeyConventions, Modifiers, PasteControl, PointerKind, PointerPhase,
    Preferences, ScrollAxis, ScrollBar, ScrollDelta, ScrollEvent, ScrollPhase, Scroller,
    ScrollerMotion, ScrollerMove, ScrollerName, Scrolling, Sheets, SpellChecker,
};
use interface_kit::{KitScroller, KitScrollerPlace, KitScrollerResponse};

use crate::support::pointer;

const ROW: ScrollerName = ScrollerName("toolbar row");
const BAR: Rect = Rect::new(Point::new(16.0, 278.0), Size::new(358.0, 50.0));
const IN_BAR: Point = Point::new(200.0, 300.0);
const ABOVE_BAR: Point = Point::new(200.0, 100.0);

fn state(scrolling: Scrolling) -> HostState {
    HostState {
        area: AppArea {
            size: Size::new(390.0, 844.0),
            scale: Scale(1.0),
            covered: Insets::default(),
            keyboard: None,
            window_buttons: None,
        },
        abilities: HostAbilities {
            primary_pointer: PointerKind::Finger,
            draws_caret: false,
            draws_selection: false,
            handles_selection_gestures: false,
            scrolling,
            key_conventions: KeyConventions::ControlKey,
            haptics: Haptics::NotPlayed,
            edit_menu: EditMenu::None,
            menus: host_contract::Menus::Drawn,
            alerts: host_contract::Alerts::Drawn,
            day_pickers: host_contract::DayPickers::Drawn,
            paste_control: PasteControl::Drawn,
            segmented_controls: host_contract::SegmentedControls::Drawn,
            covered_top: host_contract::CoveredTop::Backed,
            secrets: host_contract::Secrets::Unavailable,
            window_growth: host_contract::WindowGrowth::EitherSide,
            spell_checker: SpellChecker::None,
            sheets: Sheets::NotShown,
            held_rows: host_contract::HeldRows::TimedByApp,
            text_look_up: host_contract::TextLookUp::None,
            settings_platform: "linux",
            host_platform: host_contract::HostPlatform::Linux,
        },
        preferences: Preferences {
            appearance: Appearance::Light,
            double_click_interval: Duration::from_millis(500),
            caret_blink_interval: None,
            reduce_motion: false,
            body_text_size: 13,
            time_zone: host_contract::TimeZoneOffsets::utc(),
            replaces_misspelled_words: false,
            capitalizes_sentences: false,
        },
        gesture_values: host_contract::GestureValues::LEFT_TO_THE_KIT,
        sheet: None,
    }
}

const fn at(millis: u64, kind: HostEventKind) -> HostEvent {
    HostEvent {
        time: HostTime(Duration::from_millis(millis)),
        kind,
    }
}

fn row_on(scrolling: Scrolling) -> KitScroller {
    let mut row = KitScroller::new(ROW, ScrollAxis::Horizontal, ScrollBar::Hidden);
    row.handle_event(&at(0, HostEventKind::Started(state(scrolling))));
    row.place(KitScrollerPlace {
        region: BAR,
        content_length: 900.0,
        line_length: 20.0,
    });
    row
}

fn drained(row: &mut KitScroller) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    row.drain_requests(&mut requests);
    requests
}

const fn row_scroller(region: Rect, scroller_offset: f64, moved: ScrollerMove) -> Scroller {
    Scroller {
        name: ROW,
        axis: ScrollAxis::Horizontal,
        region,
        extent: 900.0,
        scroller_offset,
        scroll_bar: ScrollBar::Hidden,
        moved,
    }
}

const fn scroll(millis: u64, phase: ScrollPhase, delta: Vector, position: Point) -> HostEvent {
    at(
        millis,
        HostEventKind::Scroll(ScrollEvent {
            delta: ScrollDelta::Pixels(delta),
            phase,
            position,
            modifiers: Modifiers::NONE,
        }),
    )
}

const fn moved_by(scroller_offset: f64, motion: ScrollerMotion) -> HostEvent {
    at(
        16,
        HostEventKind::ScrollerMoved {
            scroller: ROW,
            scroller_offset,
            motion,
        },
    )
}

#[test]
fn with_host_scrollers_it_sets_its_scroller_once_and_again_only_when_it_changes() {
    let mut row = row_on(Scrolling::HostScroller);

    let first = drained(&mut row);
    let unchanged = drained(&mut row);
    let moved_bar = Rect::new(Point::new(16.0, 260.0), Size::new(358.0, 50.0));
    row.place(KitScrollerPlace {
        region: moved_bar,
        content_length: 900.0,
        line_length: 20.0,
    });

    assert_eq!(
        first,
        [HostRequest::SetScroller(row_scroller(
            BAR,
            0.0,
            ScrollerMove::Jump
        ))]
    );
    assert_eq!(unchanged, []);
    assert_eq!(
        drained(&mut row),
        [HostRequest::SetScroller(row_scroller(
            moved_bar,
            0.0,
            ScrollerMove::KeepMotion
        ))]
    );
}

#[test]
fn with_host_scrollers_it_follows_its_own_scroller_and_never_sends_the_move_back() {
    let mut row = row_on(Scrolling::HostScroller);
    drained(&mut row);

    let other = row.handle_event(&at(
        16,
        HostEventKind::ScrollerMoved {
            scroller: ScrollerName("notebook"),
            scroller_offset: 300.0,
            motion: ScrollerMotion::Dragging,
        },
    ));
    let own = row.handle_event(&moved_by(-12.5, ScrollerMotion::Dragging));

    assert_eq!(
        other,
        KitScrollerResponse {
            taken: false,
            moved: false,
            only_rounded: false,
        }
    );
    assert_eq!(
        own,
        KitScrollerResponse {
            taken: true,
            moved: true,
            only_rounded: false,
        }
    );
    assert_eq!(row.offset(), -12.5);
    assert_eq!(row.motion(), ScrollerMotion::Dragging);
    assert_eq!(drained(&mut row), []);
}

#[test]
fn a_move_by_the_app_is_sent_with_how_it_is_applied() {
    let mut row = row_on(Scrolling::HostScroller);
    drained(&mut row);
    row.handle_event(&moved_by(200.0, ScrollerMotion::Settled));

    row.move_to(0.0, ScrollerMove::Jump);

    assert_eq!(row.offset(), 0.0);
    assert_eq!(
        drained(&mut row),
        [HostRequest::SetScroller(row_scroller(
            BAR,
            0.0,
            ScrollerMove::Jump
        ))]
    );
}

#[test]
fn a_settled_move_beside_the_offset_the_app_put_it_at_is_rounding_only_as_the_answer_to_that_move()
{
    let mut row = row_on(Scrolling::HostScroller);
    drained(&mut row);
    row.move_to(13.27, ScrollerMove::Jump);
    drained(&mut row);

    let answer = row.handle_event(&moved_by(13.333, ScrollerMotion::Settled));
    let by_the_person = row.handle_event(&moved_by(13.667, ScrollerMotion::Settled));

    assert!(answer.only_rounded);
    assert!(!by_the_person.only_rounded);
}

#[test]
fn a_settled_move_beside_the_offset_the_app_put_it_at_is_no_rounding_once_a_drag_answered_it() {
    let mut row = row_on(Scrolling::HostScroller);
    drained(&mut row);
    row.move_to(300.0, ScrollerMove::Jump);
    drained(&mut row);

    row.handle_event(&moved_by(320.0, ScrollerMotion::Dragging));
    let let_go = row.handle_event(&moved_by(300.333, ScrollerMotion::Settled));

    assert!(!let_go.only_rounded);
}

#[test]
fn hidden_it_takes_no_input_and_its_scroller_is_removed_until_it_is_placed_again() {
    let mut row = row_on(Scrolling::HostScroller);
    drained(&mut row);

    row.hide();
    let removed = drained(&mut row);
    let moved = row.handle_event(&moved_by(40.0, ScrollerMotion::Dragging));

    assert_eq!(removed, [HostRequest::RemoveScroller(ROW)]);
    assert!(!moved.taken);
    assert_eq!(drained(&mut row), []);
}

#[test]
fn with_app_momentum_it_sends_no_scroller_and_a_sideways_trackpad_gesture_over_it_scrolls_it() {
    let mut row = row_on(Scrolling::AppMomentum);

    let down = row.handle_event(&scroll(
        0,
        ScrollPhase::FingerStart,
        Vector::default(),
        IN_BAR,
    ));
    let first_move = row.handle_event(&scroll(
        10,
        ScrollPhase::FingerMove,
        Vector::new(30.0, 4.0),
        IN_BAR,
    ));
    let across = row.handle_event(&scroll(
        20,
        ScrollPhase::FingerMove,
        Vector::new(0.0, 30.0),
        IN_BAR,
    ));

    assert_eq!(drained(&mut row), []);
    assert!(!down.taken);
    assert_eq!(
        first_move,
        KitScrollerResponse {
            taken: true,
            moved: true,
            only_rounded: false,
        }
    );
    assert!(across.taken);
    assert_eq!(row.offset(), 30.0);
    assert_eq!(row.motion(), ScrollerMotion::Dragging);
}

#[test]
fn with_app_momentum_a_gesture_that_starts_mostly_up_and_down_is_declined_whole() {
    let mut row = row_on(Scrolling::AppMomentum);

    row.handle_event(&scroll(
        0,
        ScrollPhase::FingerStart,
        Vector::default(),
        IN_BAR,
    ));
    let first_move = row.handle_event(&scroll(
        10,
        ScrollPhase::FingerMove,
        Vector::new(4.0, 30.0),
        IN_BAR,
    ));
    let sideways = row.handle_event(&scroll(
        20,
        ScrollPhase::FingerMove,
        Vector::new(40.0, 0.0),
        IN_BAR,
    ));
    let lifted = row.handle_event(&scroll(
        30,
        ScrollPhase::FingerEnd,
        Vector::default(),
        IN_BAR,
    ));

    assert!(!first_move.taken && !sideways.taken && !lifted.taken);
    assert_eq!(row.offset(), 0.0);
}

#[test]
fn with_app_momentum_a_gesture_that_starts_outside_it_and_a_wheel_away_from_it_are_not_its() {
    let mut row = row_on(Scrolling::AppMomentum);

    row.handle_event(&scroll(
        0,
        ScrollPhase::FingerStart,
        Vector::default(),
        ABOVE_BAR,
    ));
    let moved_onto_it = row.handle_event(&scroll(
        10,
        ScrollPhase::FingerMove,
        Vector::new(30.0, 0.0),
        IN_BAR,
    ));
    let wheel_away = row.handle_event(&scroll(
        20,
        ScrollPhase::Wheel,
        Vector::new(30.0, 0.0),
        ABOVE_BAR,
    ));
    let wheel_up_and_down = row.handle_event(&scroll(
        30,
        ScrollPhase::Wheel,
        Vector::new(0.0, 30.0),
        IN_BAR,
    ));
    let wheel_sideways = row.handle_event(&scroll(
        40,
        ScrollPhase::Wheel,
        Vector::new(25.0, 0.0),
        IN_BAR,
    ));

    assert!(!moved_onto_it.taken && !wheel_away.taken && !wheel_up_and_down.taken);
    assert!(wheel_sideways.taken);
    assert_eq!(row.offset(), 25.0);
}

#[test]
fn with_app_momentum_a_wheel_that_clicks_moves_it_by_its_line_length_and_stops_at_its_ends() {
    let mut row = row_on(Scrolling::AppMomentum);
    let lines = |x: f32| {
        at(
            0,
            HostEventKind::Scroll(ScrollEvent {
                delta: ScrollDelta::Lines(Vector::new(x, 0.0)),
                phase: ScrollPhase::Wheel,
                position: IN_BAR,
                modifiers: Modifiers::NONE,
            }),
        )
    };

    row.handle_event(&lines(2.0));
    let after_two = row.offset();
    row.handle_event(&lines(-5.0));
    let past_start = row.offset();
    row.handle_event(&lines(100.0));

    assert_eq!((after_two, past_start), (40.0, 0.0));
    assert_eq!(row.offset(), 542.0);
}

#[test]
fn with_app_momentum_lifting_the_fingers_at_2000_pixels_a_second_carries_it_on_to_its_end() {
    let mut row = row_on(Scrolling::AppMomentum);
    row.handle_event(&scroll(
        0,
        ScrollPhase::FingerStart,
        Vector::default(),
        IN_BAR,
    ));
    for step in 1..=5 {
        row.handle_event(&scroll(
            step * 10,
            ScrollPhase::FingerMove,
            Vector::new(20.0, 0.0),
            IN_BAR,
        ));
    }

    let lifted = row.handle_event(&scroll(
        55,
        ScrollPhase::FingerEnd,
        Vector::default(),
        IN_BAR,
    ));
    let frame_asked = drained(&mut row);
    row.advance(HostTime(Duration::from_millis(155)));
    let after_100_ms = row.offset();
    row.advance(HostTime(Duration::from_secs(10)));

    assert!(lifted.taken);
    assert_eq!(frame_asked, [HostRequest::Frame]);
    assert_eq!(row.motion(), ScrollerMotion::Settled);
    assert_eq!(after_100_ms.round(), 281.0);
    assert_eq!(row.offset(), 542.0);
    assert_eq!(drained(&mut row), []);
}

#[test]
fn with_app_momentum_a_finger_dragged_along_it_scrolls_it_and_a_mouse_drag_does_not() {
    let mut row = row_on(Scrolling::AppMomentum);
    let finger = |phase, x| {
        at(
            0,
            HostEventKind::Pointer(pointer(PointerKind::Finger, phase, x, 300.0)),
        )
    };
    let mouse = |phase, x| {
        at(
            0,
            HostEventKind::Pointer(pointer(PointerKind::Mouse, phase, x, 300.0)),
        )
    };

    let down = row.handle_event(&finger(PointerPhase::Down, 300.0));
    let short = row.handle_event(&finger(PointerPhase::Move, 295.0));
    let dragged = row.handle_event(&finger(PointerPhase::Move, 200.0));
    row.handle_event(&finger(PointerPhase::Cancel, 200.0));
    let after_finger = row.offset();
    row.handle_event(&mouse(PointerPhase::Down, 300.0));
    let mouse_dragged = row.handle_event(&mouse(PointerPhase::Move, 100.0));

    assert!(!down.taken && !short.taken);
    assert_eq!(
        dragged,
        KitScrollerResponse {
            taken: true,
            moved: true,
            only_rounded: false,
        }
    );
    assert_eq!(after_finger, 100.0);
    assert!(!mouse_dragged.taken);
    assert_eq!(row.offset(), 100.0);
}

#[test]
fn placed_with_less_content_it_keeps_its_offset_within_its_ends() {
    let mut row = row_on(Scrolling::AppMomentum);
    row.move_to(500.0, ScrollerMove::Jump);

    row.place(KitScrollerPlace {
        region: BAR,
        content_length: 600.0,
        line_length: 20.0,
    });

    assert_eq!(row.offset(), 242.0);
}

fn flick_at_100_pixels_a_second(row: &mut KitScroller) {
    row.handle_event(&scroll(
        0,
        ScrollPhase::FingerStart,
        Vector::default(),
        IN_BAR,
    ));
    for step in 1..=5 {
        row.handle_event(&scroll(
            step * 10,
            ScrollPhase::FingerMove,
            Vector::new(1.0, 0.0),
            IN_BAR,
        ));
    }
    row.handle_event(&scroll(
        55,
        ScrollPhase::FingerEnd,
        Vector::default(),
        IN_BAR,
    ));
}

#[test]
fn with_app_momentum_it_moves_in_whole_pixels_and_carries_the_fraction_to_the_next_scroll() {
    let mut row = row_on(Scrolling::AppMomentum);
    let wheel = |x: f32| scroll(0, ScrollPhase::Wheel, Vector::new(x, 0.0), IN_BAR);

    row.handle_event(&wheel(0.6));
    let after_one = row.offset();
    row.handle_event(&wheel(0.6));
    let after_two = row.offset();
    row.handle_event(&wheel(-0.6));

    assert_eq!((after_one, after_two), (0.0, 1.0));
    assert_eq!(row.offset(), 1.0);
}

#[test]
fn with_app_momentum_its_momentum_waits_with_a_wake_for_a_whole_pixel_a_refresh_away_and_stops_after_its_last()
 {
    let mut row = row_on(Scrolling::AppMomentum);
    flick_at_100_pixels_a_second(&mut row);
    let lifted = drained(&mut row);

    row.advance(HostTime(Duration::from_millis(770)));
    let offset_before_its_last_pixel = row.offset();
    let asked_before_its_last_pixel = drained(&mut row);
    let wake = row.wake_at();
    let woken = row.handle_event(&at(814, HostEventKind::Wake));
    let asked_at_the_wake = drained(&mut row);
    row.advance(HostTime(Duration::from_millis(814)));

    assert_eq!(lifted, [HostRequest::Frame]);
    assert_eq!(offset_before_its_last_pixel, 43.0);
    assert_eq!(asked_before_its_last_pixel, []);
    assert_eq!(wake.map(|wake| wake.0.as_millis()), Some(813));
    assert!(woken.taken);
    assert_eq!(asked_at_the_wake, [HostRequest::Frame]);
    assert_eq!(row.offset(), 44.0);
    assert_eq!(row.motion(), ScrollerMotion::Settled);
    assert_eq!(row.wake_at(), None);
    assert_eq!(drained(&mut row), []);
}

#[test]
fn with_app_momentum_a_move_that_keeps_its_motion_carries_the_momentum_along() {
    let mut kept = row_on(Scrolling::AppMomentum);
    let mut moved = row_on(Scrolling::AppMomentum);
    flick_at_100_pixels_a_second(&mut kept);
    flick_at_100_pixels_a_second(&mut moved);
    kept.advance(HostTime(Duration::from_millis(100)));
    moved.advance(HostTime(Duration::from_millis(100)));

    moved.move_to(moved.offset() + 100.0, ScrollerMove::KeepMotion);
    kept.advance(HostTime(Duration::from_millis(400)));
    moved.advance(HostTime(Duration::from_millis(400)));

    assert_eq!(moved.motion(), ScrollerMotion::Decelerating);
    assert_eq!(moved.offset() - kept.offset(), 100.0);
}

#[test]
fn with_app_momentum_an_animated_move_keeps_the_momentum_going_from_where_it_lands() {
    let mut row = row_on(Scrolling::AppMomentum);
    flick_at_100_pixels_a_second(&mut row);
    row.advance(HostTime(Duration::from_millis(100)));

    row.move_to(row.offset() + 100.0, ScrollerMove::Animate);
    let landed = row.offset();
    row.advance(HostTime(Duration::from_millis(400)));

    assert_eq!(landed, 109.0);
    assert_eq!(row.motion(), ScrollerMotion::Decelerating);
    assert_eq!(row.offset(), 129.0);
}

#[test]
fn with_app_momentum_a_jump_stops_the_momentum() {
    let mut row = row_on(Scrolling::AppMomentum);
    flick_at_100_pixels_a_second(&mut row);
    row.advance(HostTime(Duration::from_millis(100)));

    row.move_to(100.0, ScrollerMove::Jump);
    row.advance(HostTime(Duration::from_millis(400)));

    assert_eq!(row.motion(), ScrollerMotion::Settled);
    assert_eq!(row.offset(), 100.0);
}

#[test]
fn with_host_scrollers_a_move_that_keeps_its_motion_keeps_how_far_it_bounces_past_an_end() {
    let mut row = row_on(Scrolling::HostScroller);
    drained(&mut row);
    row.handle_event(&moved_by(-30.0, ScrollerMotion::Decelerating));

    row.move_to(-20.0, ScrollerMove::KeepMotion);

    assert_eq!(row.offset(), -20.0);
    assert_eq!(
        drained(&mut row),
        [HostRequest::SetScroller(row_scroller(
            BAR,
            -20.0,
            ScrollerMove::KeepMotion
        ))]
    );
}

#[test]
fn with_host_scrollers_a_move_after_placing_it_with_less_content_is_applied_as_that_move_says() {
    let mut row = row_on(Scrolling::HostScroller);
    drained(&mut row);
    row.handle_event(&moved_by(500.0, ScrollerMotion::Settled));
    let shorter = KitScrollerPlace {
        region: BAR,
        content_length: 600.0,
        line_length: 20.0,
    };

    row.place(shorter);
    row.move_to(200.0, ScrollerMove::KeepMotion);

    assert_eq!(
        drained(&mut row),
        [HostRequest::SetScroller(Scroller {
            extent: 600.0,
            ..row_scroller(BAR, 200.0, ScrollerMove::KeepMotion)
        })]
    );
}
