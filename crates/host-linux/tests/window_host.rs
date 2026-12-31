use std::time::Duration;

use drawing::{FrameRenderer, FrameSize};
use drawing_skia::{Image, ProcessorRenderer};
use geometry::{Insets, Point, Scale, Size, Vector};
use host_contract::{
    AppArea, Appearance, AppearanceAsked, EventOutcome, Haptics, HostAbilities, HostEventKind,
    HostRequest, HostState, HostTime, Key, KeyConventions, KeyEvent, KeyState, Lifecycle,
    ModifierKey, Modifiers, NamedKey, PointerButton, PointerEvent, PointerId, PointerKind,
    PointerPhase, PointerShape, Preferences, RequestId, ScrollDelta, ScrollEvent, ScrollPhase,
    Scrolling, ServiceFailure, ServiceRequest, ServiceResult, Sheets, SpellChecker,
};
use host_linux::{KeyPress, SurfaceSize, WheelDelta, WindowChange, WindowHost};

use host_test_apps::RecordingApp;

const AT_START: HostTime = HostTime(Duration::ZERO);

fn asking_a_frame_at_start() -> RecordingApp {
    RecordingApp::responding(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::Frame],
        _ => Vec::new(),
    })
}

#[test]
fn starts_the_app_with_the_linux_desktop_state_for_the_surface() {
    let host = WindowHost::new(
        asking_a_frame_at_start(),
        SurfaceSize {
            width: 1200,
            height: 900,
            scale_factor: 1.0,
        },
        AT_START,
    );

    assert_eq!(
        host.app().event_kinds(),
        [HostEventKind::Started(HostState {
            area: AppArea {
                size: Size::new(1200.0, 900.0),
                scale: Scale(1.0),
                covered: Insets::ZERO,
                keyboard: None,
                window_buttons: None,
            },
            abilities: HostAbilities {
                primary_pointer: PointerKind::Mouse,
                draws_caret: false,
                draws_selection: false,
                handles_selection_gestures: false,
                scrolling: Scrolling::AppMomentum,
                key_conventions: KeyConventions::ControlKey,
                haptics: Haptics::NotPlayed,
                edit_menu: host_contract::EditMenu::None,
                menus: host_contract::Menus::Drawn,
                alerts: host_contract::Alerts::Drawn,
                day_pickers: host_contract::DayPickers::Drawn,
                paste_control: host_contract::PasteControl::Drawn,
                segmented_controls: host_contract::SegmentedControls::Drawn,
                covered_top: host_contract::CoveredTop::Backed,
                secrets: host_contract::Secrets::DeviceOnly,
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
                caret_blink_interval: Some(Duration::from_millis(500)),
                reduce_motion: false,
                body_text_size: 13,
                time_zone: host_contract::TimeZoneOffsets::utc(),
                replaces_misspelled_words: false,
                capitalizes_sentences: false,
            },
            gesture_values: host_contract::GestureValues::LEFT_TO_THE_KIT,
            sheet: None,
        })]
    );
}

fn pixel(image: &Image, x: usize, y: usize) -> [u8; 4] {
    let start = (y * usize::from(image.width()) + x) * 4;
    image.premultiplied_rgba()[start..start + 4]
        .try_into()
        .unwrap()
}

#[test]
fn a_frame_is_drawn_into_the_surface_s_device_pixels() {
    let mut host = WindowHost::new(
        asking_a_frame_at_start(),
        SurfaceSize {
            width: 40,
            height: 30,
            scale_factor: 2.0,
        },
        AT_START,
    );

    let frame = host.frame(AT_START);
    let mut image = Image::blank(host.frame_size().into());
    ProcessorRenderer::new()
        .draw_frame(&frame.display_list, frame.scale, &mut image)
        .unwrap();

    assert_eq!(
        host.frame_size(),
        FrameSize {
            width: 40,
            height: 30
        }
    );
    assert_eq!(pixel(&image, 19, 19), [200, 40, 40, 255]);
    assert_eq!(pixel(&image, 20, 19), [255, 255, 255, 255]);
    assert_eq!(pixel(&image, 19, 20), [255, 255, 255, 255]);
}

#[test]
fn the_app_area_is_the_surface_divided_by_the_scale() {
    let host = WindowHost::new(
        asking_a_frame_at_start(),
        SurfaceSize {
            width: 2401,
            height: 1800,
            scale_factor: 1.5,
        },
        AT_START,
    );

    assert_eq!(host.state().area.size, Size::new(1600.6666, 1200.0));
    assert_eq!(host.state().area.scale, Scale(1.5));
}

#[test]
fn a_frame_is_wanted_only_after_the_app_asks_for_one() {
    let mut host = WindowHost::new(
        asking_a_frame_at_start(),
        SurfaceSize {
            width: 40,
            height: 30,
            scale_factor: 1.0,
        },
        AT_START,
    );
    assert!(host.wants_frame());

    host.frame(AT_START);
    assert!(!host.wants_frame());

    host.set_focus(true, HostTime(Duration::from_millis(5)));
    assert!(!host.wants_frame());
    assert_eq!(host.app().frame_times, [Duration::ZERO]);
}

const AT_SCALE_TWO: SurfaceSize = SurfaceSize {
    width: 800,
    height: 600,
    scale_factor: 2.0,
};

fn last_event(host: &WindowHost<RecordingApp>) -> HostEventKind {
    host.app().event_kinds().pop().unwrap()
}

#[test]
fn a_wheel_turned_towards_the_user_scrolls_towards_the_end_at_the_pointer() {
    let mut host = WindowHost::new(asking_a_frame_at_start(), AT_SCALE_TWO, AT_START);
    host.move_pointer(300.0, 100.0, AT_START);
    host.set_modifiers(Modifiers::NONE.with(ModifierKey::Shift));

    host.turn_wheel(
        WheelDelta::Lines { x: 0.0, y: -1.0 },
        ScrollPhase::Wheel,
        AT_START,
    );

    assert_eq!(
        last_event(&host),
        HostEventKind::Scroll(ScrollEvent {
            delta: ScrollDelta::Lines(Vector::new(0.0, 1.0)),
            phase: ScrollPhase::Wheel,
            position: Point::new(150.0, 50.0),
            modifiers: Modifiers::NONE.with(ModifierKey::Shift),
        })
    );
}

#[test]
fn a_scroll_in_device_pixels_reaches_the_app_in_pixels() {
    let mut host = WindowHost::new(asking_a_frame_at_start(), AT_SCALE_TWO, AT_START);

    host.turn_wheel(
        WheelDelta::DevicePixels { x: 6.0, y: -40.0 },
        ScrollPhase::FingerMove,
        AT_START,
    );

    assert_eq!(
        last_event(&host),
        HostEventKind::Scroll(ScrollEvent {
            delta: ScrollDelta::Pixels(Vector::new(-3.0, 20.0)),
            phase: ScrollPhase::FingerMove,
            position: Point::new(0.0, 0.0),
            modifiers: Modifiers::NONE,
        })
    );
}

#[test]
fn a_new_surface_size_sends_the_new_state_and_the_same_size_sends_nothing() {
    let mut host = WindowHost::new(asking_a_frame_at_start(), AT_SCALE_TWO, AT_START);

    host.resize(AT_SCALE_TWO, AT_START);
    assert_eq!(host.app().events.len(), 1);

    host.resize(
        SurfaceSize {
            width: 1000,
            ..AT_SCALE_TWO
        },
        AT_START,
    );
    let HostEventKind::StateChanged(state) = last_event(&host) else {
        panic!("the app was not told of the new size");
    };
    assert_eq!(state.area.size, Size::new(500.0, 300.0));
    assert_eq!(host.frame_size().width, 1000);
}

#[test]
fn hiding_and_showing_the_window_moves_the_app_to_the_background_and_back() {
    let mut host = WindowHost::new(asking_a_frame_at_start(), AT_SCALE_TWO, AT_START);

    host.set_occluded(true, AT_START);
    host.set_occluded(false, AT_START);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::Lifecycle(Lifecycle::Background),
            HostEventKind::Lifecycle(Lifecycle::Foreground),
        ]
    );
}

#[test]
fn the_window_closes_only_when_the_app_says_so_after_a_close_was_asked() {
    let mut closing = WindowHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Lifecycle(Lifecycle::CloseRequested) => vec![HostRequest::Close],
            _ => Vec::new(),
        }),
        AT_SCALE_TWO,
        AT_START,
    );
    let mut staying = WindowHost::new(asking_a_frame_at_start(), AT_SCALE_TWO, AT_START);

    closing.request_close(AT_START);
    staying.request_close(AT_START);

    assert!(closing.wants_close());
    assert!(!staying.wants_close());
}

#[test]
fn the_app_is_woken_once_the_time_it_asked_for_comes() {
    let mut host = WindowHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Started(_) => {
                vec![HostRequest::WakeAt(HostTime(Duration::from_millis(100)))]
            }
            _ => Vec::new(),
        }),
        AT_SCALE_TWO,
        AT_START,
    );
    assert_eq!(host.wake_at(), Some(HostTime(Duration::from_millis(100))));

    host.wake_if_due(HostTime(Duration::from_millis(99)));
    assert_eq!(host.app().events.len(), 1);

    host.wake_if_due(HostTime(Duration::from_millis(120)));
    assert_eq!(last_event(&host), HostEventKind::Wake);
    assert_eq!(
        host.app().events[1].time,
        HostTime(Duration::from_millis(120))
    );
    assert_eq!(host.wake_at(), None);
}

#[test]
fn a_wake_is_due_from_the_time_the_app_asked_for_until_it_is_woken() {
    let mut host = WindowHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Started(_) => {
                vec![HostRequest::WakeAt(HostTime(Duration::from_millis(100)))]
            }
            _ => Vec::new(),
        }),
        AT_SCALE_TWO,
        AT_START,
    );

    let due_before = host.wake_is_due(HostTime(Duration::from_millis(99)));
    let due_at = host.wake_is_due(HostTime(Duration::from_millis(100)));
    host.wake_if_due(HostTime(Duration::from_millis(100)));

    assert_eq!(
        (
            due_before,
            due_at,
            host.wake_is_due(HostTime(Duration::from_millis(120)))
        ),
        (false, true, false)
    );
}

#[test]
fn a_host_service_is_answered_as_unavailable_once_the_turn_ends() {
    let mut host = WindowHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Started(_) => vec![HostRequest::Service {
                id: RequestId(7),
                service: ServiceRequest::ReadClipboard {
                    formats: Vec::new(),
                },
            }],
            _ => Vec::new(),
        }),
        AT_SCALE_TWO,
        AT_START,
    );
    assert_eq!(host.app().events.len(), 1);

    host.end_turn(HostTime(Duration::from_millis(3)));
    host.end_turn(HostTime(Duration::from_millis(4)));

    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::ServiceReply {
            id: RequestId(7),
            result: ServiceResult::Failed(ServiceFailure::Unavailable),
        }]
    );
}

const SMALL_SURFACE: SurfaceSize = SurfaceSize {
    width: 400,
    height: 300,
    scale_factor: 1.0,
};

#[test]
fn a_host_keeping_requests_gives_each_request_the_app_made_once_in_order() {
    let mut host = WindowHost::keeping_requests(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Started(_) => vec![HostRequest::Frame],
            HostEventKind::Scroll(_) => vec![
                HostRequest::WakeAt(HostTime(Duration::from_millis(30))),
                HostRequest::Frame,
            ],
            _ => Vec::new(),
        }),
        SMALL_SURFACE,
        SpellChecker::None,
        AT_START,
    );
    host.turn_wheel(
        WheelDelta::Lines { x: 0.0, y: 1.0 },
        ScrollPhase::Wheel,
        AT_START,
    );

    assert_eq!(
        host.take_kept_requests(),
        [
            HostRequest::Frame,
            HostRequest::WakeAt(HostTime(Duration::from_millis(30))),
            HostRequest::Frame,
        ]
    );
    assert_eq!(host.take_kept_requests(), []);
    assert!(host.wants_frame());
}

#[test]
fn a_host_keeping_requests_leaves_its_host_services_for_the_caller_to_answer() {
    let mut host = WindowHost::keeping_requests(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Started(_) => vec![HostRequest::Service {
                id: RequestId(7),
                service: ServiceRequest::ReadClipboard {
                    formats: Vec::new(),
                },
            }],
            _ => Vec::new(),
        }),
        SMALL_SURFACE,
        SpellChecker::None,
        AT_START,
    );

    host.end_turn(HostTime(Duration::from_millis(3)));
    let answered_by_the_turn = host.app().events.len();
    host.answer_service(
        RequestId(7),
        ServiceResult::Failed(ServiceFailure::Refused),
        HostTime(Duration::from_millis(5)),
    );

    assert_eq!(answered_by_the_turn, 1);
    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::ServiceReply {
            id: RequestId(7),
            result: ServiceResult::Failed(ServiceFailure::Refused),
        }]
    );
}

#[test]
fn a_host_not_keeping_requests_gives_none() {
    let mut host = WindowHost::new(asking_a_frame_at_start(), SMALL_SURFACE, AT_START);

    assert_eq!(host.take_kept_requests(), []);
    assert!(host.wants_frame());
}

#[test]
fn a_resize_to_the_same_surface_sends_nothing_and_is_ignored() {
    let mut host = WindowHost::new(asking_a_frame_at_start(), SMALL_SURFACE, AT_START);

    let outcome = host.resize(SMALL_SURFACE, AT_START);

    assert_eq!(outcome, host_contract::EventOutcome::Ignored);
    assert_eq!(host.app().event_kinds().len(), 1);
}

const fn mouse(
    phase: PointerPhase,
    position: Point,
    button: Option<PointerButton>,
) -> HostEventKind {
    HostEventKind::Pointer(PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Mouse,
        phase,
        position,
        button,
        modifiers: Modifiers::NONE,
        told_late_by: Duration::ZERO,
    })
}

#[test]
fn a_pointer_that_moves_reaches_the_app_in_pixels() {
    let mut host = WindowHost::new(asking_a_frame_at_start(), AT_SCALE_TWO, AT_START);

    host.move_pointer(300.0, 100.0, AT_START);

    assert_eq!(
        last_event(&host),
        mouse(PointerPhase::Move, Point::new(150.0, 50.0), None)
    );
}

#[test]
fn a_button_pressed_and_released_reaches_the_app_at_the_pointer() {
    let mut host = WindowHost::new(asking_a_frame_at_start(), AT_SCALE_TWO, AT_START);
    host.move_pointer(300.0, 100.0, AT_START);

    host.press_button(PointerButton::Primary, AT_START);
    assert_eq!(
        last_event(&host),
        mouse(
            PointerPhase::Down,
            Point::new(150.0, 50.0),
            Some(PointerButton::Primary)
        )
    );
    host.release_button(PointerButton::Primary, AT_START);
    assert_eq!(
        last_event(&host),
        mouse(
            PointerPhase::Up,
            Point::new(150.0, 50.0),
            Some(PointerButton::Primary)
        )
    );
}

#[test]
fn the_appearance_the_app_asks_for_is_a_change_the_window_makes_once() {
    for (asked, drawn_in) in [
        (AppearanceAsked::Always(Appearance::Dark), Appearance::Dark),
        (AppearanceAsked::PlatformsOwn, Appearance::Light),
    ] {
        let mut host = WindowHost::new(
            RecordingApp::responding(move |kind| match kind {
                HostEventKind::Started(_) => vec![HostRequest::SetAppearance(asked)],
                _ => Vec::new(),
            }),
            AT_SCALE_TWO,
            AT_START,
        );

        assert_eq!(
            host.take_window_changes(),
            [WindowChange::Appearance(drawn_in)]
        );
        assert_eq!(host.take_window_changes(), []);
    }
}

#[test]
fn the_pointer_shape_the_app_asks_for_is_kept_for_the_window_once() {
    let mut host = WindowHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Pointer(_) => vec![HostRequest::PointerShape(PointerShape::Text)],
            _ => Vec::new(),
        }),
        AT_SCALE_TWO,
        AT_START,
    );
    assert_eq!(host.take_pointer_shape(), None);

    host.move_pointer(300.0, 100.0, AT_START);

    assert_eq!(host.take_pointer_shape(), Some(PointerShape::Text));
    assert_eq!(host.take_pointer_shape(), None);
}

#[test]
fn a_key_reaches_the_app_with_the_modifier_keys_held_and_its_text() {
    let mut host = WindowHost::new(asking_a_frame_at_start(), AT_SCALE_TWO, AT_START);
    host.set_modifiers(Modifiers::NONE.with(ModifierKey::Shift));

    host.press_key(
        KeyPress {
            key: Key::Character("A".to_owned()),
            text: Some("A".to_owned()),
            repeat: false,
        },
        AT_START,
    );

    assert_eq!(
        last_event(&host),
        HostEventKind::Key(KeyEvent {
            key: Key::Character("A".to_owned()),
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE.with(ModifierKey::Shift),
            text: Some("A".to_owned()),
        })
    );
}

#[test]
fn a_key_whose_text_is_a_control_character_reaches_the_app_with_no_text() {
    let mut host = WindowHost::new(asking_a_frame_at_start(), AT_SCALE_TWO, AT_START);

    host.press_key(
        KeyPress {
            key: Key::Named(NamedKey::Backspace),
            text: Some("\u{8}".to_owned()),
            repeat: false,
        },
        AT_START,
    );

    assert_eq!(
        last_event(&host),
        HostEventKind::Key(KeyEvent {
            key: Key::Named(NamedKey::Backspace),
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
            text: None,
        })
    );
}

#[test]
fn a_release_follows_its_press_and_a_release_with_no_press_is_dropped() {
    let mut host = WindowHost::new(asking_a_frame_at_start(), AT_SCALE_TWO, AT_START);
    let arrow = Key::Named(NamedKey::ArrowLeft);

    let dropped = host.release_key(arrow.clone(), AT_START);
    host.press_key(
        KeyPress {
            key: arrow.clone(),
            text: None,
            repeat: false,
        },
        AT_START,
    );
    host.release_key(arrow.clone(), AT_START);

    let released = KeyEvent {
        key: arrow,
        state: KeyState::Released,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: None,
    };
    assert_eq!(
        (dropped, host.app().event_kinds().last().cloned()),
        (EventOutcome::Ignored, Some(HostEventKind::Key(released)))
    );
    assert_eq!(
        host.app()
            .event_kinds()
            .iter()
            .filter(|kind| matches!(kind, HostEventKind::Key(_)))
            .count(),
        2
    );
}

#[test]
fn a_wake_from_another_thread_signals_the_event_loop_and_reaches_the_app_once() {
    let mut host = WindowHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::WokenByThread => vec![HostRequest::Frame],
            _ => Vec::new(),
        }),
        SurfaceSize {
            width: 1200,
            height: 900,
            scale_factor: 1.0,
        },
        AT_START,
    );
    let signals = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&signals);
    host.signal_thread_wakes_with(move || {
        counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    let waker = host
        .app()
        .thread_waker
        .clone()
        .expect("the app has its waker");

    std::thread::spawn(move || waker.wake())
        .join()
        .expect("the waking thread ends");
    assert!(!host.wants_frame());
    host.pass_thread_wakes(AT_START);
    host.pass_thread_wakes(AT_START);

    assert_eq!(signals.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::WokenByThread]
    );
    assert!(host.wants_frame());
}
