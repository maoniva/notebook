use geometry::Size;
use host_contract::{
    ClipboardContent, ClipboardRepresentation, HostEventKind, HostRequest, Lifecycle, PointerShape,
    RequestId, ServiceFailure, ServiceRequest, ServiceResult, TextCommand,
};
use host_test::{TestHost, linux_desktop_state};

use crate::recording_app::RecordingApp;

const WINDOW: Size = Size::new(800.0, 600.0);

fn copying_app() -> RecordingApp {
    let mut next_id = 0;
    RecordingApp::responding(move |kind| match kind {
        HostEventKind::TextCommand(TextCommand::Copy) => {
            next_id += 1;
            vec![HostRequest::Service {
                id: RequestId(next_id),
                service: ServiceRequest::WriteClipboard(ClipboardContent {
                    representations: vec![ClipboardRepresentation::plain_text("copied")],
                }),
            }]
        }
        _ => Vec::new(),
    })
}

#[test]
fn every_request_the_app_made_comes_out_in_order() {
    let mut host = TestHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Started(_) => vec![
                HostRequest::PointerShape(PointerShape::Text),
                HostRequest::Frame,
            ],
            HostEventKind::WindowFocus(_) => vec![HostRequest::PointerShape(PointerShape::Arrow)],
            _ => Vec::new(),
        }),
        linux_desktop_state(WINDOW),
    );
    host.set_window_focus(true);

    assert_eq!(
        host.take_requests(),
        [
            HostRequest::PointerShape(PointerShape::Text),
            HostRequest::Frame,
            HostRequest::PointerShape(PointerShape::Arrow),
        ]
    );
    assert_eq!(host.take_requests(), []);
}

#[test]
fn a_service_is_answered_only_when_the_test_answers_it() {
    let mut host = TestHost::new(copying_app(), linux_desktop_state(WINDOW));
    host.send_text_command(TextCommand::Copy);
    host.send_text_command(TextCommand::Copy);
    let unanswered_before = host.unanswered_services().to_vec();

    host.answer_service(RequestId(2), ServiceResult::Failed(ServiceFailure::Refused));

    assert_eq!(unanswered_before, [RequestId(1), RequestId(2)]);
    assert_eq!(host.unanswered_services(), [RequestId(1)]);
    assert_eq!(
        host.app().event_kinds().last(),
        Some(&HostEventKind::ServiceReply {
            id: RequestId(2),
            result: ServiceResult::Failed(ServiceFailure::Refused),
        })
    );
}

#[test]
#[should_panic(expected = "no unanswered service request RequestId(1)")]
fn a_service_is_answered_once() {
    let mut host = TestHost::new(copying_app(), linux_desktop_state(WINDOW));
    host.send_text_command(TextCommand::Copy);
    host.answer_service(RequestId(1), ServiceResult::ClipboardWritten);

    host.answer_service(RequestId(1), ServiceResult::ClipboardWritten);
}

#[test]
#[should_panic(expected = "used the service request id RequestId(7) twice")]
fn an_app_that_uses_a_request_id_twice_fails() {
    let mut host = TestHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::TextCommand(_) => vec![HostRequest::Service {
                id: RequestId(7),
                service: ServiceRequest::ReadClipboard {
                    formats: Vec::new(),
                },
            }],
            _ => Vec::new(),
        }),
        linux_desktop_state(WINDOW),
    );
    host.send_text_command(TextCommand::Paste);

    host.send_text_command(TextCommand::Paste);
}

fn closing_app() -> RecordingApp {
    RecordingApp::responding(|kind| match kind {
        HostEventKind::Lifecycle(Lifecycle::CloseRequested) | HostEventKind::WindowFocus(_) => {
            vec![HostRequest::Close]
        }
        _ => Vec::new(),
    })
}

#[test]
fn the_window_closes_when_the_app_closes_it_after_being_asked() {
    let mut host = TestHost::new(closing_app(), linux_desktop_state(WINDOW));

    host.send_lifecycle(Lifecycle::CloseRequested);

    assert!(host.is_closed());
}

#[test]
#[should_panic(expected = "closed the window before the host asked it to close")]
fn an_app_that_closes_the_window_unasked_fails() {
    let mut host = TestHost::new(closing_app(), linux_desktop_state(WINDOW));

    host.set_window_focus(true);
}

#[test]
#[should_panic(expected = "the app drew a frame of Size { width: 800.0, height: 600.0 }")]
fn a_frame_drawn_for_an_old_app_area_fails() {
    let mut host = TestHost::new(RecordingApp::new(), linux_desktop_state(WINDOW));
    host.set_state(linux_desktop_state(Size::new(640.0, 480.0)));

    host.force_frame();
}
