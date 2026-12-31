use std::time::Duration;

use geometry::{Insets, Scale, Size};
use host_apple::{ScrollerHost, StartingState};
use host_contract::{
    AppArea, Haptics, HostAbilities, HostEventKind, HostRequest, HostState, HostTime,
    KeyConventions, Lifecycle, PointerKind, Preferences, ScreenPosition, ScrollerMotion, Scrolling,
    Sheets, SpellChecker, WindowPlace,
};
use host_macos::{
    AppKitWindowFrame, MACOS_ABILITIES, ScreenRegion, ScrollEventPhase, ScrollerMotionTracker,
    covered_by_title_bar, frame_top_left, macos_abilities, window_place,
};

use host_test_apps::RecordingApp;

use crate::support::{AT_START, WINDOW, preferences};

const LATER: HostTime = HostTime(Duration::from_millis(16));

fn asking(
    requests: impl Fn(&HostEventKind) -> Vec<HostRequest> + 'static,
) -> ScrollerHost<RecordingApp> {
    ScrollerHost::new(
        RecordingApp::responding(requests),
        StartingState {
            view: WINDOW,
            abilities: MACOS_ABILITIES,
            preferences: preferences(),
            gesture_values: host_contract::GestureValues::LEFT_TO_THE_KIT,
            window_focused: false,
        },
        AT_START,
    )
}

fn closing_when_asked() -> ScrollerHost<RecordingApp> {
    asking(|kind| match kind {
        HostEventKind::Lifecycle(Lifecycle::CloseRequested) => vec![HostRequest::Close],
        _ => Vec::new(),
    })
}

#[test]
fn starts_the_app_with_the_macos_state_for_the_window() {
    let host = asking(|_| Vec::new());

    assert_eq!(
        host.app().event_kinds(),
        [HostEventKind::Started(HostState {
            area: AppArea {
                size: Size::new(1200.0, 900.0),
                scale: Scale(2.0),
                covered: Insets {
                    top: 28.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                },
                keyboard: None,
                window_buttons: None,
            },
            abilities: HostAbilities {
                primary_pointer: PointerKind::Mouse,
                draws_caret: false,
                draws_selection: false,
                handles_selection_gestures: false,
                scrolling: Scrolling::HostScroller,
                key_conventions: KeyConventions::CommandKey,
                haptics: Haptics::Played,
                edit_menu: host_contract::EditMenu::None,
                menus: host_contract::Menus::Platform,
                alerts: host_contract::Alerts::Platform,
                day_pickers: host_contract::DayPickers::Drawn,
                paste_control: host_contract::PasteControl::Drawn,
                segmented_controls: host_contract::SegmentedControls::Drawn,
                covered_top: host_contract::CoveredTop::Backed,
                secrets: host_contract::Secrets::Unavailable,
                window_growth: host_contract::WindowGrowth::EitherSide,
                spell_checker: SpellChecker::FindsAndReplaces,
                sheets: Sheets::NotShown,
                held_rows: host_contract::HeldRows::TimedByApp,
                text_look_up: host_contract::TextLookUp::Panel,
                settings_platform: "macos",
                host_platform: host_contract::HostPlatform::Macos,
            },
            preferences: preferences(),
            gesture_values: host_contract::GestureValues::LEFT_TO_THE_KIT,
            sheet: None,
        })]
    );
}

#[test]
fn a_mac_app_signed_for_the_keychain_keeps_secrets_shared() {
    assert_eq!(
        macos_abilities(true).secrets,
        host_contract::Secrets::Shared
    );
}

#[test]
fn a_mac_app_not_signed_for_the_keychain_keeps_no_secrets() {
    assert_eq!(
        macos_abilities(false).secrets,
        host_contract::Secrets::Unavailable
    );
}

#[test]
fn the_title_bar_covers_the_band_above_the_content_layout_rect() {
    assert_eq!(
        covered_by_title_bar(900.0, 872.0),
        Insets {
            top: 28.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        }
    );
    assert_eq!(covered_by_title_bar(900.0, 900.0), Insets::ZERO);
    assert_eq!(covered_by_title_bar(900.0, 950.0), Insets::ZERO);
}

#[test]
fn a_close_asked_by_the_person_is_passed_on_and_closes_once_the_app_agrees() {
    let mut host = closing_when_asked();
    assert!(!host.wants_close());

    host.request_close(LATER);

    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::Lifecycle(Lifecycle::CloseRequested)]
    );
    assert!(host.wants_close());
}

#[test]
fn a_close_the_person_did_not_ask_for_is_ignored() {
    let host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::Close],
        _ => Vec::new(),
    });

    assert!(!host.wants_close());
}

#[test]
fn the_window_gaining_and_losing_the_keyboard_s_focus_is_sent() {
    let mut host = asking(|_| Vec::new());

    host.set_focus(true, LATER);
    host.set_focus(false, LATER);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::WindowFocus(true),
            HostEventKind::WindowFocus(false)
        ]
    );
}

#[test]
fn a_window_that_has_the_keyboard_s_focus_before_the_app_starts_tells_the_app_as_it_starts() {
    let host = ScrollerHost::new(
        RecordingApp::responding(|_| Vec::new()),
        StartingState {
            view: WINDOW,
            abilities: MACOS_ABILITIES,
            preferences: preferences(),
            gesture_values: host_contract::GestureValues::LEFT_TO_THE_KIT,
            window_focused: true,
        },
        AT_START,
    );

    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::WindowFocus(true)]
    );
}

#[test]
fn new_preferences_are_sent_once_as_a_new_state() {
    let mut host = asking(|_| Vec::new());
    let slower = Preferences {
        double_click_interval: Duration::from_millis(800),
        reduce_motion: true,
        ..preferences()
    };

    host.set_preferences(preferences(), LATER);
    host.set_preferences(slower.clone(), LATER);
    host.set_preferences(slower.clone(), LATER);

    let kinds = host.app().event_kinds();
    assert_eq!(kinds.len(), 2);
    assert_eq!(host.state().preferences, slower);
    assert_eq!(kinds[1], HostEventKind::StateChanged(host.state().clone()));
}

fn motion_after(steps: &[(ScrollEventPhase, ScrollEventPhase)]) -> ScrollerMotion {
    let mut tracker = ScrollerMotionTracker::default();
    for &(gesture, momentum) in steps {
        tracker.scroll_event(gesture, momentum);
    }
    tracker.motion()
}

#[test]
fn the_scroller_is_settled_before_anything_scrolls_it() {
    assert_eq!(
        ScrollerMotionTracker::default().motion(),
        ScrollerMotion::Settled
    );
}

#[test]
fn fingers_on_the_trackpad_drag_the_scroller() {
    use ScrollEventPhase::{Absent, Began, Changed, MayBegin};

    assert_eq!(
        motion_after(&[(MayBegin, Absent)]),
        ScrollerMotion::Dragging
    );
    assert_eq!(
        motion_after(&[(MayBegin, Absent), (Began, Absent), (Changed, Absent)]),
        ScrollerMotion::Dragging
    );
}

#[test]
fn after_the_fingers_lift_the_scroller_decelerates_until_the_live_scroll_ends() {
    use ScrollEventPhase::{Absent, Began, Changed, Ended};
    let mut tracker = ScrollerMotionTracker::default();

    tracker.scroll_event(Began, Absent);
    tracker.scroll_event(Ended, Absent);
    let after_lifting = tracker.motion();
    tracker.scroll_event(Absent, Began);
    tracker.scroll_event(Absent, Changed);
    let in_momentum = tracker.motion();
    tracker.scroll_event(Absent, Ended);
    let after_momentum = tracker.motion();
    tracker.live_scroll_ended();

    assert_eq!(
        [after_lifting, in_momentum, after_momentum, tracker.motion()],
        [
            ScrollerMotion::Decelerating,
            ScrollerMotion::Decelerating,
            ScrollerMotion::Decelerating,
            ScrollerMotion::Settled,
        ]
    );
}

#[test]
fn fingers_that_lift_without_scrolling_leave_the_scroller_settled() {
    use ScrollEventPhase::{Absent, Cancelled, MayBegin};

    assert_eq!(
        motion_after(&[(MayBegin, Absent), (Cancelled, Absent)]),
        ScrollerMotion::Settled
    );
}

#[test]
fn a_wheel_that_clicks_leaves_the_scroller_settled() {
    use ScrollEventPhase::{Absent, Began};

    assert_eq!(
        motion_after(&[(Began, Absent), (Absent, Absent)]),
        ScrollerMotion::Settled
    );
}

#[test]
fn a_window_region_is_read_as_a_leased_display_names_it() {
    assert_eq!(
        ScreenRegion::parse("-983,1080,1440,900"),
        Some(ScreenRegion {
            x: -983.0,
            y: 1080.0,
            width: 1440.0,
            height: 900.0,
        })
    );
    assert_eq!(ScreenRegion::parse("-983,1080,1440"), None);
    assert_eq!(ScreenRegion::parse("left,1080,1440,900"), None);
    assert_eq!(ScreenRegion::parse("0,0,0,900"), None);
}

#[test]
fn a_window_in_a_region_below_the_main_display_has_its_top_left_where_appkit_counts_it() {
    let region = ScreenRegion {
        x: -983.0,
        y: 1080.0,
        width: 1440.0,
        height: 900.0,
    };

    let placed = region.window_frame(1200.0, 900.0, 1080.0);

    assert_eq!(placed, (-983.0, -900.0, 1200.0, 900.0));
}

#[test]
fn a_window_larger_than_its_region_is_fitted_into_it() {
    let region = ScreenRegion {
        x: 100.0,
        y: 50.0,
        width: 800.0,
        height: 600.0,
    };

    let placed = region.window_frame(1200.0, 900.0, 1080.0);

    assert_eq!(placed, (100.0, 430.0, 800.0, 600.0));
}

#[test]
fn the_window_s_place_is_its_inside_and_its_top_left_counted_down_from_the_main_display_s_top() {
    let window = AppKitWindowFrame {
        frame: (100.0, 200.0, 800.0, 632.0),
        inside: (800.0, 600.0),
        zoomed: false,
        main_display_height: 1080.0,
    };

    assert_eq!(
        window_place(window, None),
        WindowPlace {
            size: Size::new(800.0, 600.0),
            position: Some(ScreenPosition { x: 100, y: 248 }),
            maximised: false,
        }
    );
    assert_eq!(
        frame_top_left(ScreenPosition { x: 100, y: 248 }, 1080.0),
        (100.0, 832.0)
    );
}

#[test]
fn a_zoomed_window_keeps_the_place_it_had_before() {
    let before = WindowPlace {
        size: Size::new(800.0, 600.0),
        position: Some(ScreenPosition { x: 100, y: 248 }),
        maximised: false,
    };
    let zoomed = AppKitWindowFrame {
        frame: (0.0, 0.0, 1920.0, 1055.0),
        inside: (1920.0, 1023.0),
        zoomed: true,
        main_display_height: 1080.0,
    };

    assert_eq!(
        window_place(zoomed, Some(before)),
        WindowPlace {
            maximised: true,
            ..before
        }
    );
}
