use drawing::{Colour, DisplayItem, DisplayList, Group};
use drawing_skia::SplitOntoSurfaces;
use geometry::{Point, Rect, Scale, Scaling, Size};
use host_contract::{
    App, ClippedPlace, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind,
    HostRequest, HostState, LaidPlatformView, PasteControl, PasteControlColours, PlatformView,
    PlatformViewSlot, SheetFrame, SlotKey, TextInputDocument,
};
use host_test::{TestHost, draw_over_selection_image, ios_state, linux_desktop_state};

const RECT: Rect = Rect::new(Point::new(0.0, 40.0), Size::new(100.0, 60.0));

const PASTE_CONTROL: PlatformView = PlatformView::PasteControl(PasteControlColours {
    ink: Colour::BLACK,
    fill: Colour::WHITE,
});

const fn slot(key: u64, view: PlatformView) -> DisplayItem {
    DisplayItem::PlatformViewSlot(PlatformViewSlot {
        key: SlotKey(key),
        view,
        rect: RECT,
        takes_presses: true,
    })
}

const fn laid(key: u64, view: PlatformView) -> LaidPlatformView {
    LaidPlatformView {
        key: SlotKey(key),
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
    sheets_dismissed: u64,
    drawn_last: Vec<DisplayItem>,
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
            HostEventKind::SheetDismissed => {
                self.sheets_dismissed += 1;
                self.requests.push(HostRequest::ShowSheet { height: 200.0 });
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
            display_list.push(slot(1, PlatformView::SelectionViews));
        }
        display_list.push(fill.clone());
        if state.abilities.paste_control == PasteControl::Platform {
            display_list.push(slot(2, PASTE_CONTROL));
            display_list.push(fill);
        }
        for item in &self.drawn_last {
            display_list.push(item.clone());
        }
        Frame {
            size: state.area.size,
            scale: state.area.scale,
            display_list,
            sheet: state.sheet.map(|sheet| {
                let mut display_list = DisplayList::new();
                display_list.push(slot(2 + self.sheets_dismissed, PASTE_CONTROL));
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
        sheets_dismissed: 0,
        drawn_last: Vec::new(),
    }
}

#[test]
fn the_test_host_records_each_slot_of_the_last_frame_and_the_surfaces_it_is_split_onto() {
    let mut host = TestHost::new(giver(), ios_state(Size::new(390.0, 600.0)));
    host.refresh();

    assert_eq!(
        host.last_slots(),
        [
            laid(1, PlatformView::SelectionViews),
            laid(2, PASTE_CONTROL)
        ]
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

fn draw_last(drawn_last: Vec<DisplayItem>) {
    let giver = SlotGiver {
        drawn_last,
        ..giver()
    };
    TestHost::new(giver, ios_state(Size::new(390.0, 600.0))).force_frame();
}

const fn small_fill_at_top(top: f32) -> DisplayItem {
    DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, top), Size::new(10.0, 10.0)),
        colour: Colour::WHITE,
    }
}

#[test]
#[should_panic(expected = "[GroupFadedInParts]")]
fn a_group_that_fades_in_parts_fails_the_test() {
    let mut items = DisplayList::new();
    for item in [
        small_fill_at_top(200.0),
        slot(3, PASTE_CONTROL),
        small_fill_at_top(50.0),
    ] {
        items.push(item);
    }

    draw_last(vec![DisplayItem::Group(Group::new(items).faded(100))]);
}

#[test]
#[should_panic(expected = "[MoreSurfacesThanAllowed]")]
fn more_surfaces_than_a_frame_may_have_fail_the_test() {
    let slot_and_fill_over_it = |key| [slot(key, PASTE_CONTROL), small_fill_at_top(50.0)];

    draw_last([3, 4, 5].map(slot_and_fill_over_it).concat());
}

#[test]
fn the_slots_in_the_sheet_are_recorded_apart_from_the_app_area_s() {
    let asking_for_a_sheet = SlotGiver {
        asks_for_sheet: true,
        ..giver()
    };
    let mut host = TestHost::new(asking_for_a_sheet, ios_state(Size::new(390.0, 600.0)));

    host.force_frame();

    assert_eq!(host.last_slots_in_sheet(), [laid(2, PASTE_CONTROL)]);
    assert_eq!(host.last_slots().len(), 2);
}

#[test]
#[should_panic(expected = "two slots of one area the same key")]
fn two_slots_with_one_key_fail_the_test() {
    draw_last(vec![slot(2, PASTE_CONTROL)]);
}

#[test]
fn a_sheet_opened_again_with_no_frame_between_counts_its_slots_anew() {
    let asking_for_a_sheet = SlotGiver {
        asks_for_sheet: true,
        ..giver()
    };
    let mut host = TestHost::new(asking_for_a_sheet, ios_state(Size::new(390.0, 600.0)));
    host.force_frame();

    host.dismiss_sheet();
    host.force_frame();

    let slots = host.last_numbered_slots_in_sheet();
    assert_eq!((slots[0].laid.key, slots[0].number), (SlotKey(3), 1));
}

#[test]
fn the_image_over_the_selection_holds_only_what_is_drawn_after_the_selection_views() {
    let fill = |left: f32, colour| DisplayItem::FillRect {
        rect: Rect::new(Point::new(left, 0.0), Size::new(10.0, 10.0)),
        colour,
    };
    let list = |items: Vec<DisplayItem>| {
        let mut list = DisplayList::new();
        for item in items {
            list.push(item);
        }
        list
    };
    let pane = DisplayItem::Group(Group::new(list(vec![
        fill(0.0, Colour::WHITE),
        slot(1, PlatformView::SelectionViews),
        fill(10.0, Colour::WHITE),
    ])));
    let frame = Frame {
        size: Size::new(30.0, 10.0),
        scale: Scale(1.0),
        display_list: list(vec![pane, fill(20.0, Colour::BLACK)]),
        sheet: None,
    };

    let image = draw_over_selection_image(&frame);

    let pixel_at = |x: usize| image.premultiplied_rgba()[x * 4..x * 4 + 4].to_vec();
    assert_eq!(pixel_at(5), [0, 0, 0, 0]);
    assert_eq!(pixel_at(15), [255, 255, 255, 255]);
    assert_eq!(pixel_at(25), [0, 0, 0, 255]);
}
