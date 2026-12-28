use drawing::DisplayList;
use geometry::{Insets, Point, Rect, Scale, Size};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostState, Key, KeyEvent, KeyState, Modifiers, SheetArea, SheetFrame, TextInputDocument,
};
use host_test::{TestHost, ios_state, linux_desktop_state};

use crate::recording_app::RecordingApp;

const PHONE: Size = Size::new(390.0, 600.0);

fn key(letter: &str) -> KeyEvent {
    KeyEvent {
        key: Key::Character(letter.to_owned()),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: None,
    }
}

fn asked_by(letter: &str) -> Vec<HostRequest> {
    match letter {
        "s" => vec![HostRequest::ShowSheet { height: 336.0 }],
        "t" => vec![HostRequest::ShowSheet { height: 200.0 }],
        "c" => vec![HostRequest::CloseSheet],
        _ => Vec::new(),
    }
}

fn app_asking_by_letter() -> RecordingApp {
    RecordingApp::responding(|kind| match kind {
        HostEventKind::Key(KeyEvent {
            key: Key::Character(letter),
            ..
        }) => asked_by(letter),
        _ => Vec::new(),
    })
}

fn phone_with_sheet(sheet: Option<SheetArea>) -> HostState {
    HostState {
        sheet,
        ..ios_state(PHONE)
    }
}

const fn sheet_of(width: f32, height: f32) -> SheetArea {
    SheetArea {
        size: Size::new(width, height),
        covered: Insets::ZERO,
    }
}

#[test]
fn a_sheet_the_app_asks_for_is_reported_at_once_as_wide_as_the_app_area() {
    let mut host = TestHost::new(app_asking_by_letter(), ios_state(PHONE));
    host.send_key(key("s"));

    assert_eq!(
        host.app().event_kinds().last(),
        Some(&HostEventKind::StateChanged(phone_with_sheet(Some(
            sheet_of(390.0, 336.0)
        ))))
    );
}

#[test]
fn asking_again_while_the_sheet_shows_gives_it_another_height() {
    let mut host = TestHost::new(app_asking_by_letter(), ios_state(PHONE));
    host.send_key(key("s"));
    host.send_key(key("t"));

    assert_eq!(host.state().sheet, Some(sheet_of(390.0, 200.0)));
}

#[test]
fn a_sheet_the_app_closes_is_gone_from_the_state_and_no_dismissal_follows() {
    let mut host = TestHost::new(app_asking_by_letter(), ios_state(PHONE));
    host.send_key(key("s"));
    host.send_key(key("c"));

    assert_eq!(
        host.app().event_kinds().last(),
        Some(&HostEventKind::StateChanged(phone_with_sheet(None)))
    );
}

#[test]
fn a_sheet_the_person_dismisses_is_gone_from_the_state_before_the_app_is_told() {
    let mut host = TestHost::new(app_asking_by_letter(), ios_state(PHONE));
    host.send_key(key("s"));
    host.dismiss_sheet();

    let told = host.app().event_kinds();
    assert_eq!(
        told[told.len() - 2..],
        [
            HostEventKind::StateChanged(phone_with_sheet(None)),
            HostEventKind::SheetDismissed
        ]
    );
}

#[test]
fn a_sheet_lies_below_every_app_area() {
    assert_eq!(
        sheet_of(390.0, 336.0).place(),
        Rect::new(Point::new(0.0, 8192.0), Size::new(390.0, 336.0))
    );
}

#[test]
#[should_panic(expected = "the app asked for a sheet of a host that shows none")]
fn a_test_fails_whose_app_asks_a_host_without_sheets_for_one() {
    let mut host = TestHost::new(app_asking_by_letter(), linux_desktop_state(PHONE));
    host.send_key(key("s"));
}

#[test]
#[should_panic(expected = "no sheet shows for the person to dismiss")]
fn a_test_fails_that_dismisses_a_sheet_that_is_not_there() {
    TestHost::new(app_asking_by_letter(), ios_state(PHONE)).dismiss_sheet();
}

struct SheetDrawer {
    asks: bool,
    drawn: Option<Size>,
}

impl App for SheetDrawer {
    fn handle_event(&mut self, _: HostEvent) -> EventOutcome {
        EventOutcome::Handled
    }

    fn draw_frame(&mut self, _: FrameRequest) -> Frame {
        Frame {
            size: PHONE,
            scale: Scale(1.0),
            display_list: DisplayList::new(),
            sheet: self.drawn.map(|size| SheetFrame {
                size,
                display_list: DisplayList::new(),
            }),
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        None
    }

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        if std::mem::take(&mut self.asks) {
            requests.push(HostRequest::ShowSheet { height: 336.0 });
        }
    }
}

fn draw(asks: bool, drawn: Option<Size>) {
    TestHost::new(SheetDrawer { asks, drawn }, ios_state(PHONE)).force_frame();
}

#[test]
fn a_frame_may_draw_the_sheet_that_shows() {
    draw(true, Some(Size::new(390.0, 336.0)));
}

#[test]
#[should_panic(expected = "the app drew a sheet of Some")]
fn a_test_fails_whose_app_draws_a_sheet_that_does_not_show() {
    draw(false, Some(Size::new(390.0, 336.0)));
}

#[test]
#[should_panic(expected = "the app drew a sheet of Some")]
fn a_test_fails_whose_app_draws_the_sheet_at_another_size() {
    draw(true, Some(Size::new(390.0, 200.0)));
}
