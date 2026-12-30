use drawing::DisplayList;
use geometry::{Insets, Point, Rect, Scale, Size, Vector};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostState, Key, KeyEvent, KeyState, Modifiers, PointerPhase, ScrollAxis, ScrollBar, Scroller,
    ScrollerMove, ScrollerName, SheetArea, SheetFrame, TextInputDocument,
};
use host_test::{KeyboardOverSheet, TestHost, ios_state, linux_desktop_state};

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

const IN_SHEET: ScrollerName = ScrollerName("in sheet");

const fn scroller_in_sheet(scroller_offset: f64) -> HostRequest {
    HostRequest::SetScroller(Scroller {
        name: IN_SHEET,
        region: Rect::new(Point::new(0.0, 8292.0), Size::new(390.0, 236.0)),
        axis: ScrollAxis::Vertical,
        extent: 900.0,
        scroller_offset,
        moved: ScrollerMove::Jump,
        scroll_bar: ScrollBar::Shown,
    })
}

fn asked_by(letter: &str) -> Vec<HostRequest> {
    match letter {
        "s" => vec![HostRequest::ShowSheet { height: 336.0 }],
        "t" => vec![HostRequest::ShowSheet { height: 200.0 }],
        "c" => vec![HostRequest::CloseSheet],
        "0" => vec![scroller_in_sheet(0.0)],
        "5" => vec![scroller_in_sheet(50.0)],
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

const KEYBOARD: KeyboardOverSheet = KeyboardOverSheet {
    covered_height: 120.0,
    added_sheet_height: 80.0,
};

const fn sheet_under_keyboard(height: f32) -> SheetArea {
    SheetArea {
        size: Size::new(390.0, height),
        covered: Insets::new(0.0, 0.0, 120.0, 0.0),
    }
}

#[test]
fn a_keyboard_over_the_sheet_covers_its_foot_makes_it_taller_and_is_none_of_the_app_area_s() {
    let mut host = TestHost::new(app_asking_by_letter(), ios_state(PHONE));
    host.send_key(key("s"));
    host.set_keyboard_over_sheet(Some(KEYBOARD));
    let raised = host.app().event_kinds().last().cloned();
    host.send_key(key("t"));
    let at_another_height = host.state().sheet;
    host.set_keyboard_over_sheet(None);

    assert_eq!(
        raised,
        Some(HostEventKind::StateChanged(phone_with_sheet(Some(
            sheet_under_keyboard(416.0)
        ))))
    );
    assert_eq!(at_another_height, Some(sheet_under_keyboard(280.0)));
    assert_eq!(
        host.state(),
        &phone_with_sheet(Some(sheet_of(390.0, 200.0)))
    );
}

#[test]
fn a_keyboard_over_the_sheet_goes_with_it() {
    let mut host = TestHost::new(app_asking_by_letter(), ios_state(PHONE));
    host.send_key(key("s"));
    host.set_keyboard_over_sheet(Some(KEYBOARD));
    host.send_key(key("c"));
    host.send_key(key("s"));
    let after_a_close = host.state().sheet;
    host.set_keyboard_over_sheet(Some(KEYBOARD));
    host.dismiss_sheet();
    host.send_key(key("s"));

    assert_eq!(after_a_close, Some(sheet_of(390.0, 336.0)));
    assert_eq!(host.state().sheet, Some(sheet_of(390.0, 336.0)));
}

#[test]
#[should_panic(expected = "no sheet shows for a keyboard to cover")]
fn a_test_fails_that_raises_a_keyboard_over_a_sheet_that_is_not_there() {
    TestHost::new(app_asking_by_letter(), ios_state(PHONE)).set_keyboard_over_sheet(Some(KEYBOARD));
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

fn panned(letters: &[&str], start: Point, movement: Vector) -> (bool, Option<f64>) {
    let mut host = TestHost::new(app_asking_by_letter(), ios_state(PHONE));
    for letter in letters {
        host.send_key(key(letter));
    }
    host.pan_platform_finger(start, movement);
    let offset = host.scroller(IN_SHEET).map(|kept| kept.scroller_offset);
    (host.state().sheet.is_some(), offset)
}

const OVER_THE_SCROLLER: Point = Point::new(200.0, 8392.0);
const ABOVE_THE_SCROLLER: Point = Point::new(200.0, 8242.0);

#[test]
fn a_pan_down_on_a_sheet_dismisses_it_but_where_its_scroller_can_go_back() {
    let down = Vector::new(10.0, 120.0);

    assert_eq!(
        panned(&["s", "0"], ABOVE_THE_SCROLLER, down),
        (false, Some(0.0))
    );
    assert_eq!(
        panned(&["s", "0"], OVER_THE_SCROLLER, down),
        (false, Some(0.0))
    );
    assert_eq!(
        panned(&["s", "5"], OVER_THE_SCROLLER, down),
        (true, Some(0.0))
    );
}

#[test]
fn the_app_is_told_of_a_finger_on_the_sheet_and_that_the_pan_took_it() {
    for (kind, letter, movement) in [
        (HitKind::Background, "0", Vector::new(0.0, 120.0)),
        (HitKind::Background, "5", Vector::new(0.0, 120.0)),
        (HitKind::Control, "0", Vector::new(0.0, 120.0)),
        (HitKind::Control, "5", Vector::new(0.0, 120.0)),
        (HitKind::Control, "0", Vector::new(0.0, -120.0)),
    ] {
        let mut app = app_asking_by_letter();
        app.hit_kind_everywhere = Some(kind);
        let mut host = TestHost::new(app, ios_state(PHONE));
        host.send_key(key("s"));
        host.send_key(key(letter));

        host.pan_platform_finger(OVER_THE_SCROLLER, movement);

        let phases: Vec<PointerPhase> = (host.app().event_kinds().into_iter())
            .filter_map(|kind| match kind {
                HostEventKind::Pointer(pointer) => Some(pointer.phase),
                _ => None,
            })
            .collect();
        assert_eq!(phases, [PointerPhase::Down, PointerPhase::Cancel]);
    }
}

#[test]
fn a_pan_down_from_a_toolbar_in_the_sheet_is_the_app_s() {
    let mut app = app_asking_by_letter();
    app.hit_kind_everywhere = Some(HitKind::Toolbar);
    let mut host = TestHost::new(app, ios_state(PHONE));
    host.send_key(key("s"));
    host.send_key(key("5"));

    host.pan_platform_finger(OVER_THE_SCROLLER, Vector::new(0.0, 120.0));

    let lifted = host.app().event_kinds().last().is_some_and(
        |kind| matches!(kind, HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Up),
    );
    assert!(lifted);
    assert!(host.state().sheet.is_some());
    assert_eq!(
        host.scroller(IN_SHEET).map(|kept| kept.scroller_offset),
        Some(50.0)
    );
}

#[test]
fn a_pan_up_or_across_a_sheet_leaves_it_there() {
    let up = Vector::new(10.0, -120.0);
    let across = Vector::new(120.0, 10.0);

    assert_eq!(
        panned(&["s", "0"], OVER_THE_SCROLLER, up),
        (true, Some(120.0))
    );
    assert_eq!(
        panned(&["s", "0"], ABOVE_THE_SCROLLER, up),
        (true, Some(0.0))
    );
    assert_eq!(
        panned(&["s", "0"], OVER_THE_SCROLLER, across),
        (true, Some(0.0))
    );
}

#[test]
fn a_pan_down_on_the_app_area_leaves_the_sheet_there() {
    let on_the_app = Point::new(200.0, 100.0);

    assert_eq!(
        panned(&["s"], on_the_app, Vector::new(0.0, 120.0)),
        (true, None)
    );
}
