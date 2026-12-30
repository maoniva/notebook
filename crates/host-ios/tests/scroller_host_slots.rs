use std::collections::VecDeque;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Scale, Scaling, Size};
use host_apple::{ScrollerHost, SlotArea, SlotInArea};
use host_contract::{
    App, ClippedPlace, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind,
    HostRequest, LaidPlatformView, Lifecycle, PasteControlColours, PlatformView, PlatformViewSlot,
    SheetFrame, SlotKey, TextInputDocument,
};

use crate::support::{AT_START, LATER, SHEET, set_sheet, starting_on_a_phone};

const AREA: Size = Size::new(375.0, 812.0);

struct FrameGiver {
    frames: VecDeque<Frame>,
    requests: Vec<HostRequest>,
}

impl App for FrameGiver {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        match event.kind {
            HostEventKind::Started(_) | HostEventKind::Lifecycle(Lifecycle::Foreground) => {
                self.requests.push(HostRequest::ShowSheet { height: 200.0 });
            }
            HostEventKind::Lifecycle(Lifecycle::Background) => {
                self.requests.push(HostRequest::CloseSheet);
            }
            _ => {}
        }
        EventOutcome::Handled
    }

    fn draw_frame(&mut self, _: FrameRequest) -> Frame {
        self.frames.pop_front().expect("a frame the test gave")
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

const fn slot(key: u64, view: PlatformView, y: f32) -> PlatformViewSlot {
    PlatformViewSlot {
        key: SlotKey(key),
        view,
        rect: Rect::new(Point::new(20.0, y), Size::new(60.0, 30.0)),
        takes_presses: true,
    }
}

const fn selection(y: f32) -> PlatformViewSlot {
    slot(1, PlatformView::SelectionViews, y)
}

const fn paste(y: f32) -> PlatformViewSlot {
    let colours = PasteControlColours {
        ink: Colour::opaque(0, 0, 0),
        fill: Colour::opaque(255, 255, 255),
    };
    slot(2, PlatformView::PasteControl(colours), y)
}

fn laid(slot: PlatformViewSlot) -> LaidPlatformView {
    LaidPlatformView {
        key: slot.key,
        view: slot.view,
        place: ClippedPlace {
            rect: slot.rect,
            clips: Vec::new(),
        },
        opacity: 255,
        scaling: Scaling::NONE,
        takes_presses: true,
    }
}

fn in_app_area(slot: PlatformViewSlot) -> SlotInArea {
    SlotInArea {
        area: SlotArea::App,
        slot: laid(slot),
    }
}

fn in_sheet(slot: PlatformViewSlot) -> SlotInArea {
    SlotInArea {
        area: SlotArea::Sheet,
        slot: laid(slot),
    }
}

fn list(slots: &[PlatformViewSlot]) -> DisplayList {
    let mut list = DisplayList::new();
    for slot in slots {
        list.push(DisplayItem::PlatformViewSlot(slot.clone()));
    }
    list
}

fn frame(app_area: &[PlatformViewSlot], sheet: Option<&[PlatformViewSlot]>) -> Frame {
    Frame {
        size: AREA,
        scale: Scale(3.0),
        display_list: list(app_area),
        sheet: sheet.map(|slots| SheetFrame {
            size: SHEET.size,
            display_list: list(slots),
        }),
    }
}

fn showing_a_sheet(frames: impl Into<VecDeque<Frame>>) -> ScrollerHost<FrameGiver> {
    let mut host = ScrollerHost::new(
        FrameGiver {
            frames: frames.into(),
            requests: Vec::new(),
        },
        starting_on_a_phone(),
        AT_START,
    );
    host.take_sheet_change();
    set_sheet(&mut host, SHEET, AT_START);
    host
}

#[test]
fn the_slots_of_a_frame_are_given_each_with_the_area_it_lies_in() {
    let mut host = showing_a_sheet([frame(
        &[paste(700.0)],
        Some(&[selection(40.0), paste(60.0)]),
    )]);
    assert_eq!(host.slots(), []);

    host.frame(LATER);

    assert_eq!(
        host.slots(),
        [
            in_app_area(paste(700.0)),
            in_sheet(selection(40.0)),
            in_sheet(paste(60.0)),
        ]
    );
    assert_eq!(
        (
            host.paste_controls(SlotArea::App),
            host.paste_controls(SlotArea::Sheet)
        ),
        (vec![laid(paste(700.0))], vec![laid(paste(60.0))])
    );
}

#[test]
fn a_frame_that_leaves_the_sheet_its_picture_leaves_it_its_slots() {
    let mut host = showing_a_sheet([
        frame(&[selection(300.0)], Some(&[paste(60.0)])),
        frame(&[selection(310.0)], None),
        frame(&[], Some(&[])),
    ]);

    host.frame(LATER);
    host.frame(LATER);
    assert_eq!(
        host.slots(),
        [in_app_area(selection(310.0)), in_sheet(paste(60.0))]
    );

    host.frame(LATER);
    assert_eq!(host.slots(), []);
}

fn with_a_slot_in_each_area() -> ScrollerHost<FrameGiver> {
    let mut host = showing_a_sheet([frame(&[paste(700.0)], Some(&[paste(60.0)]))]);
    host.frame(LATER);
    host
}

#[test]
fn a_sheet_the_app_closed_has_no_slots() {
    let mut host = with_a_slot_in_each_area();

    host.set_lifecycle(Lifecycle::Background, LATER);

    assert_eq!(host.slots(), [in_app_area(paste(700.0))]);
}

#[test]
fn a_sheet_the_person_dismissed_has_no_slots() {
    let mut host = with_a_slot_in_each_area();

    host.dismiss_sheet(LATER);

    assert_eq!(host.slots(), [in_app_area(paste(700.0))]);
}

#[test]
fn a_sheet_closed_and_asked_for_again_has_no_slots_until_a_frame_draws_it() {
    let mut host = showing_a_sheet([
        frame(&[], Some(&[paste(60.0)])),
        frame(&[], Some(&[paste(80.0)])),
    ]);
    host.frame(LATER);

    host.set_lifecycle(Lifecycle::Background, LATER);
    host.set_lifecycle(Lifecycle::Foreground, LATER);
    assert_eq!(host.state().sheet, Some(SHEET));
    assert_eq!(host.slots(), []);

    host.frame(LATER);
    assert_eq!(host.slots(), [in_sheet(paste(80.0))]);
}
