use std::time::Duration;

use drawing::{FrameRenderer, FrameSize};
use drawing_skia::{Image, ProcessorRenderer};
use geometry::{Insets, Point, Rect, Scale, Size};
use host_apple::{ScrollViewPlace, ScrollerChange, ScrollerHost, StartingState, ViewSize};
use host_contract::{
    AppArea, Appearance, HostEventKind, HostRequest, HostState, HostTime, Lifecycle, Preferences,
    RequestId, ScrollAxis, ScrollBar, Scroller, ScrollerMotion, ScrollerMove, ScrollerName,
    ServiceFailure, ServiceRequest, ServiceResult,
};
use host_ios::IOS_ABILITIES;

use host_test_apps::RecordingApp;

const AT_START: HostTime = HostTime(Duration::ZERO);
const LATER: HostTime = HostTime(Duration::from_millis(16));

const PHONE: ViewSize = ViewSize {
    width: 375.0,
    height: 812.0,
    scale: 3.0,
    window_buttons: None,
    covered: Insets {
        top: 50.0,
        right: 0.0,
        bottom: 34.0,
        left: 0.0,
    },
};

fn fallback_preferences() -> Preferences {
    Preferences {
        appearance: Appearance::Light,
        double_click_interval: Duration::from_millis(500),
        caret_blink_interval: Some(Duration::from_millis(500)),
        reduce_motion: false,
        body_text_size: 13,
        time_zone: host_contract::TimeZoneOffsets::utc(),
        replaces_misspelled_words: false,
        capitalizes_sentences: false,
    }
}

fn asking(
    requests: impl Fn(&HostEventKind) -> Vec<HostRequest> + 'static,
) -> ScrollerHost<RecordingApp> {
    ScrollerHost::new(
        RecordingApp::responding(requests),
        StartingState {
            view: PHONE,
            abilities: IOS_ABILITIES,
            preferences: fallback_preferences(),
            gesture_values: host_ios::IOS_GESTURE_VALUES,
            window_focused: false,
        },
        AT_START,
    )
}

const NOTEBOOK: ScrollerName = ScrollerName("notebook");
const ROW: ScrollerName = ScrollerName("toolbar row");
const SCREEN: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(375.0, 812.0));
const BAR: Rect = Rect::new(Point::new(16.0, 300.0), Size::new(343.0, 50.0));

const fn notebook(extent: f64, offset: f64, moved: ScrollerMove) -> Scroller {
    Scroller {
        name: NOTEBOOK,
        axis: ScrollAxis::Vertical,
        region: SCREEN,
        extent,
        scroller_offset: offset,
        scroll_bar: ScrollBar::Shown,
        moved,
    }
}

const fn row_at(region: Rect, offset: f64) -> Scroller {
    Scroller {
        name: ROW,
        axis: ScrollAxis::Horizontal,
        region,
        extent: 900.0,
        scroller_offset: offset,
        scroll_bar: ScrollBar::Hidden,
        moved: ScrollerMove::KeepMotion,
    }
}

const fn set_scroller(extent: f64, offset: f64, moved: ScrollerMove) -> HostRequest {
    HostRequest::SetScroller(notebook(extent, offset, moved))
}

const fn set(scroller: Scroller, offset_moved: bool) -> ScrollerChange {
    ScrollerChange::Set {
        scroller,
        offset_moved,
    }
}

fn asking_with_notebook(
    requests: impl Fn(&HostEventKind) -> Vec<HostRequest> + 'static,
) -> ScrollerHost<RecordingApp> {
    let mut host = asking(move |kind| match kind {
        HostEventKind::Started(_) => vec![set_scroller(9000.0, 0.0, ScrollerMove::Jump)],
        _ => requests(kind),
    });
    host.take_scroller_changes();
    host
}

#[test]
fn starts_the_app_with_the_ios_state_for_the_view() {
    let host = asking(|_| Vec::new());

    assert_eq!(
        host.app().event_kinds(),
        [HostEventKind::Started(HostState {
            area: AppArea {
                size: Size::new(375.0, 812.0),
                scale: Scale(3.0),
                covered: Insets {
                    top: 50.0,
                    right: 0.0,
                    bottom: 34.0,
                    left: 0.0,
                },
                keyboard: None,
                window_buttons: None,
            },
            abilities: IOS_ABILITIES,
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
            gesture_values: host_ios::IOS_GESTURE_VALUES,
            sheet: None,
        })]
    );
}

#[test]
fn a_frame_is_drawn_into_the_view_s_device_pixels() {
    let mut host = ScrollerHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Started(_) => vec![HostRequest::Frame],
            _ => Vec::new(),
        }),
        StartingState {
            view: ViewSize {
                width: 20.0,
                height: 15.0,
                scale: 2.0,
                window_buttons: None,
                covered: Insets::ZERO,
            },
            abilities: IOS_ABILITIES,
            preferences: fallback_preferences(),
            gesture_values: host_ios::IOS_GESTURE_VALUES,
            window_focused: false,
        },
        AT_START,
    );
    assert!(host.wants_frame());

    let frame = host.frame(LATER);
    let mut image = Image::blank(host.frame_size().into());
    ProcessorRenderer::new()
        .draw_frame(&frame.display_list, frame.scale, &mut image)
        .unwrap();

    assert!(!host.wants_frame());
    assert_eq!(
        host.frame_size(),
        FrameSize {
            width: 40,
            height: 30
        }
    );
    let pixel = |x: usize, y: usize| {
        let start = (y * 40 + x) * 4;
        image.premultiplied_rgba()[start..start + 4].to_vec()
    };
    assert_eq!(pixel(19, 19), [200, 40, 40, 255]);
    assert_eq!(pixel(20, 20), [255, 255, 255, 255]);
}

#[test]
fn a_move_of_a_scroller_is_sent_once_with_its_name_and_motion() {
    let mut host = asking_with_notebook(|_| Vec::new());

    host.move_scroller(place(NOTEBOOK, 120.0, ScrollerMotion::Dragging), LATER);
    host.move_scroller(place(NOTEBOOK, 120.0, ScrollerMotion::Dragging), LATER);
    host.move_scroller(place(NOTEBOOK, 300.0, ScrollerMotion::Decelerating), LATER);
    host.move_scroller(place(NOTEBOOK, 300.0, ScrollerMotion::Settled), LATER);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::ScrollerMoved {
                scroller: NOTEBOOK,
                scroller_offset: 120.0,
                motion: ScrollerMotion::Dragging
            },
            HostEventKind::ScrollerMoved {
                scroller: NOTEBOOK,
                scroller_offset: 300.0,
                motion: ScrollerMotion::Decelerating
            },
            HostEventKind::ScrollerMoved {
                scroller: NOTEBOOK,
                scroller_offset: 300.0,
                motion: ScrollerMotion::Settled
            },
        ]
    );
}

#[test]
fn a_scroller_where_the_app_put_it_before_any_move_is_not_reported() {
    let mut host = asking_with_notebook(|_| Vec::new());

    host.move_scroller(place(NOTEBOOK, 0.0, ScrollerMotion::Settled), LATER);

    assert_eq!(host.app().event_kinds().len(), 1);
}

#[test]
fn nothing_is_reported_of_a_scroller_that_does_not_live() {
    let mut host = asking_with_notebook(|_| Vec::new());

    host.move_scroller(place(ROW, 40.0, ScrollerMotion::Dragging), LATER);

    assert_eq!(host.app().event_kinds().len(), 1);
}

#[test]
fn a_move_the_app_asked_for_is_handed_over_and_not_reported_back() {
    let mut host = asking_with_notebook(|kind| match kind {
        HostEventKind::ScrollerMoved {
            scroller_offset: offset,
            ..
        } if *offset < 1000.0 => {
            vec![set_scroller(9000.0, 4000.0, ScrollerMove::KeepMotion)]
        }
        _ => Vec::new(),
    });

    host.move_scroller(place(NOTEBOOK, 500.0, ScrollerMotion::Decelerating), LATER);
    let changes = host.take_scroller_changes();
    host.move_scroller(place(NOTEBOOK, 4000.0, ScrollerMotion::Decelerating), LATER);

    assert_eq!(
        changes,
        [set(
            notebook(9000.0, 4000.0, ScrollerMove::KeepMotion),
            true
        )]
    );
    assert_eq!(host.take_scroller_changes(), []);
    assert_eq!(host.app().event_kinds().len(), 2);
}

#[test]
fn a_jump_stays_a_jump_when_a_later_move_keeps_the_motion() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![
            set_scroller(9000.0, 8000.0, ScrollerMove::Jump),
            set_scroller(8800.0, 7900.0, ScrollerMove::KeepMotion),
        ],
        _ => Vec::new(),
    });

    assert!(host.wants_layout());
    assert_eq!(
        host.take_scroller_changes(),
        [set(notebook(8800.0, 7900.0, ScrollerMove::Jump), true)]
    );
    assert!(!host.wants_layout());
}

#[test]
fn an_animated_move_is_handed_over_as_a_jump() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![set_scroller(9000.0, 6000.0, ScrollerMove::Animate)],
        _ => Vec::new(),
    });

    assert_eq!(
        host.take_scroller_changes(),
        [set(notebook(9000.0, 6000.0, ScrollerMove::Jump), true)]
    );
}

#[test]
fn a_change_of_the_region_alone_moves_nothing() {
    let moved_bar = Rect::new(Point::new(16.0, 280.0), Size::new(343.0, 50.0));
    let mut host = asking_with_notebook(move |kind| match kind {
        HostEventKind::Lifecycle(Lifecycle::Foreground) => {
            vec![HostRequest::SetScroller(row_at(BAR, 0.0))]
        }
        HostEventKind::Lifecycle(Lifecycle::Background) => {
            vec![HostRequest::SetScroller(row_at(moved_bar, 0.0))]
        }
        _ => Vec::new(),
    });
    host.set_lifecycle(Lifecycle::Foreground, LATER);
    let made = host.take_scroller_changes();

    host.set_lifecycle(Lifecycle::Background, LATER);

    assert_eq!(made, [set(row_at(BAR, 0.0), true)]);
    assert_eq!(
        host.take_scroller_changes(),
        [set(row_at(moved_bar, 0.0), false)]
    );
    assert_eq!(
        host.scrollers(),
        [
            notebook(9000.0, 0.0, ScrollerMove::Jump),
            row_at(moved_bar, 0.0)
        ]
    );
}

#[test]
fn a_removed_scroller_is_handed_over_and_no_longer_lives() {
    let mut host = asking_with_notebook(|kind| match kind {
        HostEventKind::Lifecycle(Lifecycle::Foreground) => {
            vec![HostRequest::SetScroller(row_at(BAR, 0.0))]
        }
        HostEventKind::Lifecycle(Lifecycle::Background) => {
            vec![HostRequest::RemoveScroller(ROW)]
        }
        _ => Vec::new(),
    });
    host.set_lifecycle(Lifecycle::Foreground, LATER);
    host.take_scroller_changes();
    host.move_scroller(place(ROW, 40.0, ScrollerMotion::Dragging), LATER);

    host.set_lifecycle(Lifecycle::Background, LATER);
    host.move_scroller(place(ROW, 80.0, ScrollerMotion::Dragging), LATER);

    assert_eq!(host.take_scroller_changes(), [ScrollerChange::Removed(ROW)]);
    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::Lifecycle(Lifecycle::Foreground),
            HostEventKind::ScrollerMoved {
                scroller: ROW,
                scroller_offset: 40.0,
                motion: ScrollerMotion::Dragging
            },
            HostEventKind::Lifecycle(Lifecycle::Background),
        ]
    );
}

#[test]
fn a_scroll_view_still_to_be_taken_away_does_not_move_the_new_scroller_of_its_name() {
    let mut host = asking_with_notebook(|kind| match kind {
        HostEventKind::Lifecycle(Lifecycle::Foreground) => {
            vec![HostRequest::SetScroller(row_at(BAR, 200.0))]
        }
        HostEventKind::Lifecycle(Lifecycle::Background) => vec![
            HostRequest::RemoveScroller(ROW),
            HostRequest::SetScroller(row_at(BAR, 300.0)),
        ],
        _ => Vec::new(),
    });
    host.set_lifecycle(Lifecycle::Foreground, LATER);
    host.take_scroller_changes();

    host.set_lifecycle(Lifecycle::Background, LATER);
    host.move_scroller(place(ROW, 200.0, ScrollerMotion::Settled), LATER);
    let changes = host.take_scroller_changes();
    host.move_scroller(place(ROW, 310.0, ScrollerMotion::Dragging), LATER);

    assert_eq!(
        changes,
        [ScrollerChange::Removed(ROW), set(row_at(BAR, 300.0), true)]
    );
    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::Lifecycle(Lifecycle::Foreground),
            HostEventKind::Lifecycle(Lifecycle::Background),
            HostEventKind::ScrollerMoved {
                scroller: ROW,
                scroller_offset: 310.0,
                motion: ScrollerMotion::Dragging
            },
        ]
    );
}

#[test]
fn a_new_size_or_new_preferences_are_sent_as_a_new_state() {
    let mut host = asking(|_| Vec::new());
    let turned = ViewSize {
        width: 812.0,
        height: 375.0,
        ..PHONE
    };

    host.resize(PHONE, LATER);
    host.resize(turned, LATER);
    host.set_preferences(
        Preferences {
            appearance: Appearance::Dark,
            ..fallback_preferences()
        },
        LATER,
    );
    host.set_preferences(
        Preferences {
            appearance: Appearance::Dark,
            ..fallback_preferences()
        },
        LATER,
    );

    let kinds = host.app().event_kinds();
    assert_eq!(kinds.len(), 3);
    assert_eq!(host.state().area.size, Size::new(812.0, 375.0));
    assert_eq!(host.state().preferences.appearance, Appearance::Dark);
    assert_eq!(kinds[2], HostEventKind::StateChanged(host.state().clone()));
}

#[test]
fn leaving_the_screen_and_coming_back_are_sent() {
    let mut host = asking(|_| Vec::new());

    host.set_lifecycle(Lifecycle::Background, LATER);
    host.set_lifecycle(Lifecycle::Foreground, LATER);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::Lifecycle(Lifecycle::Background),
            HostEventKind::Lifecycle(Lifecycle::Foreground),
        ]
    );
}

#[test]
fn every_service_request_is_answered_unavailable_when_the_layout_pass_ends() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::Service {
            id: RequestId(7),
            service: ServiceRequest::ReadClipboard {
                formats: Vec::new(),
            },
        }],
        _ => Vec::new(),
    });
    assert!(host.wants_layout());

    host.end_layout_pass(LATER);

    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::ServiceReply {
            id: RequestId(7),
            result: ServiceResult::Failed(ServiceFailure::Unavailable),
        }]
    );
    assert!(!host.wants_layout());
}

#[test]
fn a_wake_from_another_thread_signals_the_main_thread_and_reaches_the_app_once() {
    let mut host = asking(|kind| match kind {
        HostEventKind::WokenByThread => vec![HostRequest::Frame],
        _ => Vec::new(),
    });
    let _ = host.frame(AT_START);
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

    std::thread::spawn(move || {
        waker.wake();
        waker.wake();
    })
    .join()
    .expect("the waking thread ends");
    assert!(!host.wants_layout());
    host.pass_thread_wakes(LATER);
    host.pass_thread_wakes(LATER);

    assert_eq!(signals.load(std::sync::atomic::Ordering::SeqCst), 2);
    let woken = host
        .app()
        .event_kinds()
        .into_iter()
        .filter(|kind| *kind == HostEventKind::WokenByThread)
        .count();
    assert_eq!(woken, 1);
    assert!(host.wants_layout());
}

fn driven_asking(
    requests: impl Fn(&HostEventKind) -> Vec<HostRequest> + 'static,
) -> ScrollerHost<RecordingApp> {
    ScrollerHost::driven(
        RecordingApp::responding(requests),
        StartingState {
            view: PHONE,
            abilities: IOS_ABILITIES,
            preferences: fallback_preferences(),
            gesture_values: host_ios::IOS_GESTURE_VALUES,
            window_focused: false,
        },
        AT_START,
    )
}

#[test]
fn a_driven_host_keeps_every_request_for_its_driver_and_acts_on_it() {
    let mut host = driven_asking(|kind| match kind {
        HostEventKind::Started(_) => vec![
            HostRequest::Frame,
            set_scroller(2000.0, 120.0, ScrollerMove::Jump),
        ],
        _ => Vec::new(),
    });

    assert_eq!(
        host.take_kept_requests(),
        [
            HostRequest::Frame,
            set_scroller(2000.0, 120.0, ScrollerMove::Jump)
        ]
    );
    assert!(host.wants_frame());
    assert_eq!(
        host.take_scroller_changes(),
        [set(notebook(2000.0, 120.0, ScrollerMove::Jump), true)]
    );
    assert_eq!(host.take_kept_requests(), []);
}

#[test]
fn a_driven_host_leaves_service_requests_to_its_driver() {
    let mut host = driven_asking(|kind| match kind {
        HostEventKind::Started(_) => vec![HostRequest::Service {
            id: RequestId(7),
            service: ServiceRequest::ReadClipboard {
                formats: vec!["text/plain".to_owned()],
            },
        }],
        _ => Vec::new(),
    });

    host.end_layout_pass(LATER);
    let outcome = host.answer_service(RequestId(7), ServiceResult::ClipboardWritten, LATER);

    assert_eq!(outcome, host_contract::EventOutcome::Handled);
    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::ServiceReply {
            id: RequestId(7),
            result: ServiceResult::ClipboardWritten,
        }]
    );
}

const fn place(
    scroller: ScrollerName,
    scroller_offset: f64,
    motion: ScrollerMotion,
) -> ScrollViewPlace {
    ScrollViewPlace {
        scroller,
        scroller_offset,
        motion,
    }
}
