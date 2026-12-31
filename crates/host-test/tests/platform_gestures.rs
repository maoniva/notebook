use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use geometry::{Point, Rect, Size};
use host_contract::{
    App, ContestOfFinger, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind,
    HostRequest, Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase,
    ScrollAxis, ScrollBar, Scroller, ScrollerMove, ScrollerName, TextInputDocument,
};
use host_test::{PlatformGesture, TestHost, ios_state};

use crate::recording_app::RecordingApp;

const SIZE: Size = Size::new(400.0, 300.0);
const WHOLE_AREA: Rect = Rect::new(Point::new(0.0, 0.0), SIZE);
const PAGE: ScrollerName = ScrollerName("page");

struct AppWithAContest {
    recording: RecordingApp,
    contest: Rc<Cell<ContestOfFinger>>,
}

impl App for AppWithAContest {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        self.recording.handle_event(event)
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        self.recording.draw_frame(request)
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        None
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        self.recording.hit_kind(point)
    }

    fn contest_of_finger(&self, _: PointerId) -> ContestOfFinger {
        self.contest.get()
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.recording.drain_requests(requests);
    }
}

struct Run {
    host: TestHost<AppWithAContest>,
    contest: Rc<Cell<ContestOfFinger>>,
}

impl Run {
    fn with(gestures: &[PlatformGesture]) -> Self {
        let contest = Rc::new(Cell::new(ContestOfFinger::Undecided));
        let recording = RecordingApp::responding(|event| match event {
            HostEventKind::Started(_) => vec![HostRequest::SetScroller(Scroller {
                name: PAGE,
                axis: ScrollAxis::Vertical,
                region: WHOLE_AREA,
                extent: 1000.0,
                scroller_offset: 0.0,
                scroll_bar: ScrollBar::Hidden,
                moved: ScrollerMove::Jump,
            })],
            _ => Vec::new(),
        });
        let app = AppWithAContest {
            recording,
            contest: Rc::clone(&contest),
        };
        let mut host = TestHost::new(app, ios_state(SIZE));
        for gesture in gestures {
            host.let_platform_gesture_take_part(*gesture);
        }
        Self { host, contest }
    }

    fn finger(&mut self, phase: PointerPhase, x: f32, y: f32) {
        self.host.send_pointer(PointerEvent {
            pointer: PointerId(1),
            kind: PointerKind::Finger,
            phase,
            position: Point::new(x, y),
            button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                .then_some(PointerButton::Primary),
            modifiers: Modifiers::NONE,
            told_late_by: Duration::ZERO,
        });
    }

    fn begun(&self) -> Option<String> {
        self.host.platform_gestures_of_last_touch().begun
    }

    fn scrolled_to(&self) -> f64 {
        self.host.scrollers()[0].scroller_offset
    }

    fn phases_told(&self) -> Vec<PointerPhase> {
        (self.host.app().recording.events.iter())
            .filter_map(|event| match &event.kind {
                HostEventKind::Pointer(pointer) => Some(pointer.phase),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn a_scroller_s_pan_waits_until_no_gesture_of_the_app_s_may_still_win() {
    let mut run = Run::with(&[PlatformGesture::ScrollerPans]);

    run.finger(PointerPhase::Down, 200.0, 200.0);
    run.finger(PointerPhase::Move, 200.0, 150.0);
    assert_eq!(run.begun(), None);
    assert_eq!(run.scrolled_to(), 0.0);

    run.contest.set(ContestOfFinger::LeftToThePlatform);
    run.finger(PointerPhase::Move, 200.0, 140.0);
    run.finger(PointerPhase::Move, 200.0, 130.0);
    run.finger(PointerPhase::Up, 200.0, 130.0);

    assert_eq!(run.begun().as_deref(), Some("platform scroll of page"));
    assert_eq!(run.scrolled_to(), 70.0);
    assert_eq!(
        run.phases_told(),
        [
            PointerPhase::Down,
            PointerPhase::Move,
            PointerPhase::Move,
            PointerPhase::Cancel
        ]
    );
}

#[test]
fn a_sideways_drag_of_the_platform_s_waits_for_no_gesture_of_the_app_s() {
    let mut run = Run::with(&[
        PlatformGesture::ScrollerPans,
        PlatformGesture::SidewaysDragIn(WHOLE_AREA),
    ]);

    run.finger(PointerPhase::Down, 200.0, 200.0);
    run.finger(PointerPhase::Move, 209.0, 200.0);
    assert_eq!(run.begun(), None);
    run.finger(PointerPhase::Move, 210.0, 200.0);

    assert_eq!(run.begun().as_deref(), Some("platform sideways drag"));
    assert_eq!(
        run.phases_told(),
        [
            PointerPhase::Down,
            PointerPhase::Move,
            PointerPhase::Move,
            PointerPhase::Cancel
        ]
    );
}

#[test]
fn once_a_gesture_of_the_app_s_won_none_of_the_platform_s_begins() {
    let mut run = Run::with(&[
        PlatformGesture::ScrollerPans,
        PlatformGesture::HoldIn(WHOLE_AREA),
    ]);

    run.finger(PointerPhase::Down, 200.0, 200.0);
    run.contest.set(ContestOfFinger::Won);
    run.host.advance_time(Duration::from_millis(600));
    run.finger(PointerPhase::Move, 200.0, 100.0);
    run.finger(PointerPhase::Up, 200.0, 100.0);

    let outcome = run.host.platform_gestures_of_last_touch();
    assert_eq!(outcome.begun, None);
    assert_eq!(
        outcome.cancelled,
        ["platform scroll of page", "platform hold"]
    );
    assert_eq!(run.scrolled_to(), 0.0);
}
