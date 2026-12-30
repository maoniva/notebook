use drawing::{Colour, DisplayItem, DisplayList};
use drawing_skia::SplitOntoSurfaces;
use geometry::{Point, Rect, Scaling, Size};
use host_contract::{
    App, ClippedPlace, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind,
    HostRequest, HostState, LaidPlatformView, PasteControl, PasteControlColours, PlatformView,
    PlatformViewSlot, SheetFrame, TextInputDocument,
};
use host_test::{TestHost, ios_state, linux_desktop_state};

const RECT: Rect = Rect::new(Point::new(0.0, 40.0), Size::new(100.0, 60.0));

const PASTE_CONTROL: PlatformView = PlatformView::PasteControl(PasteControlColours {
    ink: Colour::BLACK,
    fill: Colour::WHITE,
});

const fn slot(view: PlatformView) -> DisplayItem {
    DisplayItem::PlatformViewSlot(PlatformViewSlot {
        view,
        rect: RECT,
        takes_presses: true,
    })
}

const fn laid(view: PlatformView) -> LaidPlatformView {
    LaidPlatformView {
        view,
        place: ClippedPlace {
            rect: RECT,
            clips: Vec::new(),
        },
        opacity: u8::MAX,
        scaling: Scaling::NONE,
        takes_presses: true,
    }
}

struct SlotGiver {
    state: Option<HostState>,
    requests: Vec<HostRequest>,
    asks_for_sheet: bool,
}

impl App for SlotGiver {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        match event.kind {
            HostEventKind::Started(state) => {
                self.state = Some(state);
                self.requests.push(HostRequest::Frame);
                if self.asks_for_sheet {
                    self.requests.push(HostRequest::ShowSheet { height: 200.0 });
                }
            }
            HostEventKind::StateChanged(state) => self.state = Some(state),
            _ => {}
        }
        EventOutcome::Handled
    }

    fn draw_frame(&mut self, _: FrameRequest) -> Frame {
        let state = self.state.as_ref().unwrap();
        let fill = DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 50.0)),
            colour: Colour::WHITE,
        };
        let mut display_list = DisplayList::new();
        display_list.push(fill.clone());
        if state.abilities.draws_selection {
            display_list.push(slot(PlatformView::SelectionViews));
        }
        display_list.push(fill.clone());
        if state.abilities.paste_control == PasteControl::Platform {
            display_list.push(slot(PASTE_CONTROL));
            display_list.push(fill);
        }
        Frame {
            size: state.area.size,
            scale: state.area.scale,
            display_list,
            sheet: state.sheet.map(|sheet| {
                let mut display_list = DisplayList::new();
                display_list.push(slot(PASTE_CONTROL));
                SheetFrame {
                    size: sheet.size,
                    display_list,
                }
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
        requests.append(&mut self.requests);
    }
}

fn surfaces_over_views(split: &SplitOntoSurfaces) -> Vec<(usize, Rect)> {
    (split.upper.iter())
        .map(|surface| (surface.views_under, surface.rect))
        .collect()
}

const fn giver() -> SlotGiver {
    SlotGiver {
        state: None,
        requests: Vec::new(),
        asks_for_sheet: false,
    }
}

#[test]
fn the_test_host_records_each_slot_of_the_last_frame_and_the_surfaces_it_is_split_onto() {
    let mut host = TestHost::new(giver(), ios_state(Size::new(390.0, 600.0)));
    host.refresh();

    assert_eq!(
        host.last_slots(),
        [laid(PlatformView::SelectionViews), laid(PASTE_CONTROL)]
    );
    assert_eq!(
        surfaces_over_views(host.last_surfaces()),
        [
            (1, Rect::new(Point::new(0.0, 0.0), Size::new(64.0, 64.0))),
            (2, Rect::new(Point::new(0.0, 0.0), Size::new(64.0, 64.0)))
        ]
    );
}

#[test]
fn a_host_without_the_platform_s_views_records_no_slot_and_one_surface() {
    let mut host = TestHost::new(giver(), linux_desktop_state(Size::new(390.0, 600.0)));
    host.refresh();

    assert_eq!(host.last_slots(), []);
    assert_eq!(surfaces_over_views(host.last_surfaces()), []);
}

#[test]
#[should_panic(expected = "a view of the platform's that this host does not lay")]
fn a_slot_in_the_sheet_for_a_view_the_host_does_not_lay_fails_the_test() {
    let mut without_paste_control = ios_state(Size::new(390.0, 600.0));
    without_paste_control.abilities.paste_control = PasteControl::Drawn;
    let asking_for_a_sheet = SlotGiver {
        asks_for_sheet: true,
        ..giver()
    };
    let mut host = TestHost::new(asking_for_a_sheet, without_paste_control);

    host.force_frame();
}

#[test]
fn the_slots_in_the_sheet_are_recorded_apart_from_the_app_area_s() {
    let asking_for_a_sheet = SlotGiver {
        asks_for_sheet: true,
        ..giver()
    };
    let mut host = TestHost::new(asking_for_a_sheet, ios_state(Size::new(390.0, 600.0)));

    host.force_frame();

    assert_eq!(host.last_slots_in_sheet(), [laid(PASTE_CONTROL)]);
    assert_eq!(host.last_slots().len(), 2);
}
