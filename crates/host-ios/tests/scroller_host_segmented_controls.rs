use std::cell::RefCell;
use std::rc::Rc;

use geometry::{Point, Size};
use host_apple::ScrollerHost;
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    RequestId, ServiceFailure, ServiceRequest, ServiceResult, SlotKey, TextInputDocument,
};
use host_shared::PlatformSegmentedControls;

use crate::support::{AT_START, LATER, starting_on_a_phone};

const MEASURING: RequestId = RequestId(4);
const CONTROL: SlotKey = SlotKey(11);

type Heard = Rc<RefCell<Vec<HostEventKind>>>;

struct AppMeasuringAControl {
    requests: Vec<HostRequest>,
    heard: Heard,
}

impl App for AppMeasuringAControl {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        if let HostEventKind::ServiceReply { .. } | HostEventKind::PlatformSegmentChosen { .. } =
            event.kind
        {
            self.heard.borrow_mut().push(event.kind);
        }
        EventOutcome::Handled
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        panic!("no frame is asked for in these tests, not {request:?}")
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        None
    }

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        requests.append(&mut self.requests);
    }
}

#[derive(Debug)]
struct TenPointsALetter;

impl PlatformSegmentedControls for TenPointsALetter {
    fn natural_size(&mut self, segments: &[&'static str]) -> Size {
        assert_eq!(segments, ["Light", "Dark"]);
        Size::new(90.0, 31.0)
    }
}

fn host_asked_for_a_controls_size() -> (ScrollerHost<AppMeasuringAControl>, Heard) {
    let heard = Heard::default();
    let app = AppMeasuringAControl {
        requests: vec![HostRequest::Service {
            id: MEASURING,
            service: ServiceRequest::MeasureSegmentedControl {
                segments: vec!["Light", "Dark"],
            },
        }],
        heard: Rc::clone(&heard),
    };
    (
        ScrollerHost::new(app, starting_on_a_phone(), AT_START),
        heard,
    )
}

#[test]
fn the_app_is_told_how_large_the_platform_makes_a_segmented_control() {
    let (mut host, heard) = host_asked_for_a_controls_size();
    host.use_segmented_controls(Box::new(TenPointsALetter));

    host.end_layout_pass(LATER);

    assert_eq!(
        *heard.borrow(),
        [HostEventKind::ServiceReply {
            id: MEASURING,
            result: ServiceResult::SegmentedControlMeasured(Size::new(90.0, 31.0)),
        }]
    );
}

#[test]
fn the_app_is_told_when_the_host_has_no_segmented_controls_of_the_platforms() {
    let (mut host, heard) = host_asked_for_a_controls_size();

    host.end_layout_pass(LATER);

    assert_eq!(
        *heard.borrow(),
        [HostEventKind::ServiceReply {
            id: MEASURING,
            result: ServiceResult::Failed(ServiceFailure::Unavailable),
        }]
    );
}

#[test]
fn a_segment_the_person_chooses_reaches_the_app_with_its_controls_key() {
    let (mut host, heard) = host_asked_for_a_controls_size();

    host.choose_platform_segment(CONTROL, 1, LATER);

    assert_eq!(
        heard.borrow().first(),
        Some(&HostEventKind::PlatformSegmentChosen {
            control: CONTROL,
            segment: 1,
        })
    );
}
