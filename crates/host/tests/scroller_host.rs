use std::time::Duration;

use drawing::{FrameRenderer, FrameSize};
use drawing_vello::{Image, ProcessorRenderer};
use geometry::{Insets, Scale, Size};
use host::apple::{ScrollerChange, ScrollerHost, StartingState, ViewSize};
use host::ios::IOS_ABILITIES;
use host_contract::{
    AppArea, Appearance, HostEventKind, HostRequest, HostState, HostTime, Lifecycle, Preferences,
    RequestId, ScrollReason, ScrollerMotion, ServiceFailure, ServiceRequest, ServiceResult,
};

use crate::recording_app::RecordingApp;

const AT_START: HostTime = HostTime(Duration::ZERO);
const LATER: HostTime = HostTime(Duration::from_millis(16));

const PHONE: ViewSize = ViewSize {
    width: 375.0,
    height: 812.0,
    scale: 3.0,
    covered: Insets {
        top: 50.0,
        right: 0.0,
        bottom: 34.0,
        left: 0.0,
    },
};

const FALLBACK_PREFERENCES: Preferences = Preferences {
    appearance: Appearance::Light,
    double_click_interval: Duration::from_millis(500),
    caret_blink_interval: Some(Duration::from_millis(500)),
    reduce_motion: false,
    body_text_size: 13,
};

fn asking(
    requests: impl Fn(&HostEventKind) -> Vec<HostRequest> + 'static,
) -> ScrollerHost<RecordingApp> {
    ScrollerHost::new(
        RecordingApp::responding(requests),
        StartingState {
            view: PHONE,
            abilities: IOS_ABILITIES,
            preferences: FALLBACK_PREFERENCES,
        },
        AT_START,
    )
}

const fn set_scroller(extent: f64, offset: f64, reason: ScrollReason) -> HostRequest {
    HostRequest::SetScroller {
        extent,
        scroller_offset: offset,
        reason,
    }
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
            },
            abilities: IOS_ABILITIES,
            preferences: Preferences {
                appearance: Appearance::Light,
                double_click_interval: Duration::from_millis(500),
                caret_blink_interval: Some(Duration::from_millis(500)),
                reduce_motion: false,
                body_text_size: 13,
            },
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
                covered: Insets::ZERO,
            },
            abilities: IOS_ABILITIES,
            preferences: FALLBACK_PREFERENCES,
        },
        AT_START,
    );
    assert!(host.wants_frame());

    let frame = host.frame(LATER);
    let mut image = Image::blank(host.frame_size().into());
    let Ok(()) = ProcessorRenderer::new().draw_frame(&frame.display_list, frame.scale, &mut image);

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
fn a_move_of_the_scroller_is_sent_once_with_its_motion() {
    let mut host = asking(|_| Vec::new());

    host.move_scroller(120.0, ScrollerMotion::Dragging, LATER);
    host.move_scroller(120.0, ScrollerMotion::Dragging, LATER);
    host.move_scroller(300.0, ScrollerMotion::Decelerating, LATER);
    host.move_scroller(300.0, ScrollerMotion::Settled, LATER);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::ScrollerMoved {
                scroller_offset: 120.0,
                motion: ScrollerMotion::Dragging
            },
            HostEventKind::ScrollerMoved {
                scroller_offset: 300.0,
                motion: ScrollerMotion::Decelerating
            },
            HostEventKind::ScrollerMoved {
                scroller_offset: 300.0,
                motion: ScrollerMotion::Settled
            },
        ]
    );
}

#[test]
fn the_scroller_at_its_start_before_any_move_is_not_reported() {
    let mut host = asking(|_| Vec::new());

    host.move_scroller(0.0, ScrollerMotion::Settled, LATER);

    assert_eq!(host.app().event_kinds().len(), 1);
}

#[test]
fn a_move_the_app_asked_for_is_handed_over_and_not_reported_back() {
    let mut host = asking(|kind| match kind {
        HostEventKind::ScrollerMoved {
            scroller_offset: offset,
            ..
        } if *offset < 1000.0 => {
            vec![set_scroller(9000.0, 4000.0, ScrollReason::KeepAnchor)]
        }
        _ => Vec::new(),
    });

    host.move_scroller(500.0, ScrollerMotion::Decelerating, LATER);
    let change = host.take_scroller_change();
    host.move_scroller(4000.0, ScrollerMotion::Decelerating, LATER);

    assert_eq!(
        change,
        Some(ScrollerChange {
            extent: 9000.0,
            scroller_offset: 4000.0,
            reason: ScrollReason::KeepAnchor,
        })
    );
    assert_eq!(host.take_scroller_change(), None);
    assert_eq!(host.app().event_kinds().len(), 2);
}

#[test]
fn a_jump_stays_a_jump_when_a_later_move_keeps_the_anchor() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![
            set_scroller(9000.0, 8000.0, ScrollReason::Jump),
            set_scroller(8800.0, 7900.0, ScrollReason::KeepAnchor),
        ],
        _ => Vec::new(),
    });

    assert!(host.wants_layout());
    assert_eq!(
        host.take_scroller_change(),
        Some(ScrollerChange {
            extent: 8800.0,
            scroller_offset: 7900.0,
            reason: ScrollReason::Jump,
        })
    );
    assert!(!host.wants_layout());
}

#[test]
fn a_reveal_is_handed_over_as_a_jump() {
    let mut host = asking(|kind| match kind {
        HostEventKind::Started(_) => vec![set_scroller(9000.0, 6000.0, ScrollReason::Reveal)],
        _ => Vec::new(),
    });

    assert_eq!(
        host.take_scroller_change(),
        Some(ScrollerChange {
            extent: 9000.0,
            scroller_offset: 6000.0,
            reason: ScrollReason::Jump,
        })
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
            ..FALLBACK_PREFERENCES
        },
        LATER,
    );
    host.set_preferences(
        Preferences {
            appearance: Appearance::Dark,
            ..FALLBACK_PREFERENCES
        },
        LATER,
    );

    let kinds = host.app().event_kinds();
    assert_eq!(kinds.len(), 3);
    assert_eq!(host.state().area.size, Size::new(812.0, 375.0));
    assert_eq!(host.state().preferences.appearance, Appearance::Dark);
    assert_eq!(kinds[2], HostEventKind::StateChanged(host.state()));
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
            preferences: FALLBACK_PREFERENCES,
        },
        AT_START,
    )
}

#[test]
fn a_driven_host_keeps_every_request_for_its_driver_and_acts_on_it() {
    let mut host = driven_asking(|kind| match kind {
        HostEventKind::Started(_) => vec![
            HostRequest::Frame,
            set_scroller(2000.0, 120.0, ScrollReason::Jump),
        ],
        _ => Vec::new(),
    });

    assert_eq!(
        host.take_kept_requests(),
        [
            HostRequest::Frame,
            set_scroller(2000.0, 120.0, ScrollReason::Jump)
        ]
    );
    assert!(host.wants_frame());
    assert_eq!(
        host.take_scroller_change(),
        Some(ScrollerChange {
            extent: 2000.0,
            scroller_offset: 120.0,
            reason: ScrollReason::Jump,
        })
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
