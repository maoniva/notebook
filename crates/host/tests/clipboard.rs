use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use host::PlatformClipboard;
use host::desktop::{SurfaceSize, WindowHost};
use host_contract::{
    ClipboardContent, ClipboardRepresentation, HostEventKind, HostRequest, HostTime, RequestId,
    ServiceFailure, ServiceRequest, ServiceResult,
};

use crate::recording_app::RecordingApp;

const AT_START: HostTime = HostTime(Duration::ZERO);
const AT_ONE: HostTime = HostTime(Duration::from_millis(1));
const AT_TWO: HostTime = HostTime(Duration::from_millis(2));

const SURFACE: SurfaceSize = SurfaceSize {
    width: 400,
    height: 300,
    scale_factor: 1.0,
};

#[derive(Debug, Default)]
struct HeldRepresentations {
    held: Vec<ClipboardRepresentation>,
    refusing: bool,
}

#[derive(Debug, Default, Clone)]
struct MemoryClipboard(Rc<RefCell<HeldRepresentations>>);

impl PlatformClipboard for MemoryClipboard {
    fn write(&mut self, content: &ClipboardContent) -> Result<(), ServiceFailure> {
        let mut clipboard = self.0.borrow_mut();
        if clipboard.refusing {
            return Err(ServiceFailure::Refused);
        }
        clipboard.held.clone_from(&content.representations);
        Ok(())
    }

    fn read(&mut self, formats: &[String]) -> Result<ClipboardContent, ServiceFailure> {
        let clipboard = self.0.borrow();
        let representations = formats
            .iter()
            .filter_map(|format| {
                clipboard
                    .held
                    .iter()
                    .find(|representation| representation.format == *format)
                    .cloned()
            })
            .collect();
        Ok(ClipboardContent { representations })
    }
}

fn made_up(text: &str) -> ClipboardRepresentation {
    ClipboardRepresentation {
        format: "text/x-made-up".to_owned(),
        bytes: text.as_bytes().to_vec(),
    }
}

const fn write_request(id: u64, representations: Vec<ClipboardRepresentation>) -> HostRequest {
    HostRequest::Service {
        id: RequestId(id),
        service: ServiceRequest::WriteClipboard(ClipboardContent { representations }),
    }
}

fn read_request(id: u64, formats: &[&str]) -> HostRequest {
    HostRequest::Service {
        id: RequestId(id),
        service: ServiceRequest::ReadClipboard {
            formats: formats.iter().map(|format| (*format).to_owned()).collect(),
        },
    }
}

#[test]
fn a_write_and_a_read_carry_every_representation_and_are_answered_once_each_when_the_turn_ends() {
    let mut host = WindowHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Started(_) => vec![
                write_request(
                    1,
                    vec![
                        ClipboardRepresentation::plain_text("Milk"),
                        made_up("Not milk"),
                    ],
                ),
                read_request(
                    2,
                    &["text/x-made-up", "text/html", "text/plain;charset=utf-8"],
                ),
            ],
            _ => Vec::new(),
        }),
        SURFACE,
        AT_START,
    );
    host.use_clipboard(Box::new(MemoryClipboard::default()));
    assert_eq!(host.app().events.len(), 1);

    host.end_turn(AT_ONE);
    host.end_turn(AT_TWO);

    assert_eq!(
        host.app().event_kinds()[1..],
        [
            HostEventKind::ServiceReply {
                id: RequestId(1),
                result: ServiceResult::ClipboardWritten,
            },
            HostEventKind::ServiceReply {
                id: RequestId(2),
                result: ServiceResult::ClipboardRead(ClipboardContent {
                    representations: vec![
                        made_up("Not milk"),
                        ClipboardRepresentation::plain_text("Milk"),
                    ],
                }),
            },
        ]
    );
}

#[test]
fn a_request_made_on_taking_a_reply_is_answered_when_the_next_turn_ends() {
    let mut host = WindowHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Started(_) => {
                vec![write_request(
                    1,
                    vec![ClipboardRepresentation::plain_text("Tea")],
                )]
            }
            HostEventKind::ServiceReply {
                id: RequestId(1), ..
            } => vec![read_request(2, &["text/plain;charset=utf-8"])],
            _ => Vec::new(),
        }),
        SURFACE,
        AT_START,
    );
    host.use_clipboard(Box::new(MemoryClipboard::default()));

    host.end_turn(AT_ONE);
    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::ServiceReply {
            id: RequestId(1),
            result: ServiceResult::ClipboardWritten,
        }]
    );

    host.end_turn(AT_TWO);
    assert_eq!(
        host.app().event_kinds()[2..],
        [HostEventKind::ServiceReply {
            id: RequestId(2),
            result: ServiceResult::ClipboardRead(ClipboardContent {
                representations: vec![ClipboardRepresentation::plain_text("Tea")],
            }),
        }]
    );
    assert_eq!(host.app().events[2].time, AT_TWO);
}

#[test]
fn a_write_the_clipboard_refuses_is_answered_refused() {
    let clipboard = MemoryClipboard::default();
    clipboard.0.borrow_mut().refusing = true;
    let mut host = WindowHost::new(
        RecordingApp::responding(|kind| match kind {
            HostEventKind::Started(_) => {
                vec![write_request(
                    1,
                    vec![ClipboardRepresentation::plain_text("Tea")],
                )]
            }
            _ => Vec::new(),
        }),
        SURFACE,
        AT_START,
    );
    host.use_clipboard(Box::new(clipboard));

    host.end_turn(AT_ONE);

    assert_eq!(
        host.app().event_kinds()[1..],
        [HostEventKind::ServiceReply {
            id: RequestId(1),
            result: ServiceResult::Failed(ServiceFailure::Refused),
        }]
    );
}
