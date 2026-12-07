use std::cell::RefCell;
use std::rc::Rc;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Scaling, Size};
use host_contract::{
    App, ClippedPlace, EventOutcome, Frame, HitKind, HostEvent, HostEventKind, HostRequest,
    PlatformPasteControl, PointerPhase,
};
use interface_kit::{
    KitApp, KitParts, Placing, Style, View, WrappedControl, WrappedShared, column,
    paste_control_place, wrapped,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch, set_time_limit_clock};

use crate::support::mouse;
use crate::view_tree::{at, frame_at, rect, sized, state, stopped_clock};

#[derive(Debug, Default)]
struct Screens {
    presses: u32,
    keeps_last_frame: bool,
}

type ScreensApp = KitApp<Rc<RefCell<Screens>>, ScreenValues, NoAction>;

#[derive(Clone, Copy)]
struct ScreenValues {
    presses: Reactive<Vec<u32>>,
    screens: WrappedShared<Screens>,
    paste_control: Reactive<Option<PlatformPasteControl>>,
}

#[derive(Clone, Copy, Debug)]
enum NoAction {}

const PRESS_MARK: Colour = Colour::opaque(200, 0, 0);
const UNDER_COLOUR: Colour = Colour::opaque(0, 200, 0);
const OVER_COLOUR: Colour = Colour::opaque(0, 0, 200);

fn draw_press_marks(
    presses: &Vec<u32>,
    _: &interface_kit::DrawContext,
    display_list: &mut DisplayList,
) {
    for &press in presses {
        display_list.push(DisplayItem::FillRect {
            rect: rect(f32::from(u16::try_from(press).unwrap_or(0)), 0.0, 1.0, 1.0),
            colour: PRESS_MARK,
        });
    }
}

struct PressCounter {
    screens: Rc<RefCell<Screens>>,
    colour: Colour,
}

impl WrappedControl for PressCounter {
    fn handle_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        match &event.kind {
            HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
                self.screens.borrow_mut().presses += 1;
                Some(EventOutcome::Handled)
            }
            _ => None,
        }
    }

    fn draw(&mut self, display_list: &mut DisplayList) {
        display_list.push(DisplayItem::FillRect {
            rect: rect(0.0, 10.0, 5.0, 5.0),
            colour: self.colour,
        });
    }

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}
}

const PASTE_CONTROL: PlatformPasteControl = PlatformPasteControl {
    place: ClippedPlace {
        rect: rect(10.0, 10.0, 60.0, 30.0),
        clip: rect(10.0, 10.0, 60.0, 30.0),
        clip_corner_radius: 8.0,
    },
    ink: Colour::opaque(0, 0, 0),
    fill: Colour::opaque(255, 255, 255),
    opacity: 255,
    scaling: Scaling::NONE,
    takes_presses: true,
};

fn press_numbers(screens: &Rc<RefCell<Screens>>) -> Vec<u32> {
    (0..screens.borrow().presses).collect()
}

fn make_values(screens: &Rc<RefCell<Screens>>) -> ScreenValues {
    ScreenValues {
        presses: Reactive::new("presses", press_numbers(screens)),
        screens: WrappedShared::new("screens", Rc::clone(screens)),
        paste_control: Reactive::new("paste control", Some(PASTE_CONTROL)),
    }
}

fn stamp_values(screens: &Rc<RefCell<Screens>>, values: &ScreenValues) {
    values.presses.set(press_numbers(screens));
}

const fn apply(_: Rc<RefCell<Screens>>, action: NoAction) -> Rc<RefCell<Screens>> {
    match action {}
}

const fn no_other_events(_: &Rc<RefCell<Screens>>, _: &HostEvent) -> Option<NoAction> {
    None
}

fn keeps_last_frame(screens: &Rc<RefCell<Screens>>) -> bool {
    screens.borrow().keeps_last_frame
}

const fn whole_area() -> Style {
    Style {
        placing: Placing::At(Point::new(0.0, 0.0)),
        ..sized(100.0, 100.0)
    }
}

fn screens_under_and_over(values: &ScreenValues) -> View<NoAction> {
    column((
        column(())
            .style(whole_area())
            .draw_from(values.presses, draw_press_marks),
        wrapped(
            "under",
            PressCounter {
                screens: values.screens.get(),
                colour: UNDER_COLOUR,
            },
        )
        .style(whole_area()),
        wrapped(
            "over",
            PressCounter {
                screens: values.screens.get(),
                colour: OVER_COLOUR,
            },
        )
        .style(whole_area())
        .draws_over_selection(),
        paste_control_place(values.paste_control),
    ))
}

fn started_screens(draws_selection: bool) -> (ScreensApp, Rc<RefCell<Screens>>) {
    set_time_limit_clock(stopped_clock);
    let screens = Rc::new(RefCell::new(Screens::default()));
    let mut app = KitApp::new(KitParts {
        model: Rc::clone(&screens),
        make_values,
        stamp_values,
        root: screens_under_and_over,
        apply,
        other_events: no_other_events,
        keeps_last_frame,
    });
    let mut host_state = state(Size::new(100.0, 100.0), 1.0);
    host_state.abilities.draws_selection = draws_selection;
    app.handle_event(at(0, HostEventKind::Started(host_state)));
    (app, screens)
}

fn fills_of(display_list: &DisplayList, fills: &mut Vec<Colour>) {
    for item in display_list.items() {
        match item {
            DisplayItem::FillRect { colour, .. } => fills.push(*colour),
            DisplayItem::Group(group) => fills_of(&group.items, fills),
            _ => {}
        }
    }
}

fn fills(display_list: &DisplayList) -> Vec<Colour> {
    let mut fills = Vec::new();
    fills_of(display_list, &mut fills);
    fills
}

fn press(app: &mut impl App, millis: u64) {
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 50.0, 50.0)),
    ));
}

#[test]
fn a_value_follows_what_a_wrapped_control_changed_once_the_control_took_its_event() {
    let (mut app, _) = started_screens(false);
    app.draw_frame(frame_at(0));

    press(&mut app, 10);
    let frame = app.draw_frame(frame_at(20));

    assert_eq!(
        fills(&frame.display_list),
        vec![PRESS_MARK, UNDER_COLOUR, OVER_COLOUR]
    );
}

#[test]
fn the_last_frame_is_handed_out_again_while_the_app_keeps_it() {
    let (mut app, screens) = started_screens(false);
    let first = app.draw_frame(frame_at(0));
    screens.borrow_mut().keeps_last_frame = true;

    press(&mut app, 10);
    let kept = app.draw_frame(frame_at(20));
    screens.borrow_mut().keeps_last_frame = false;
    let drawn = app.draw_frame(frame_at(40));

    assert_eq!(kept, first);
    assert_eq!(
        fills(&drawn.display_list),
        vec![PRESS_MARK, UNDER_COLOUR, OVER_COLOUR]
    );
}

#[test]
fn on_a_host_that_draws_the_selection_the_marked_view_and_those_after_it_draw_over_the_selection() {
    let (mut app, _) = started_screens(true);

    let frame: Frame = app.draw_frame(frame_at(0));

    assert_eq!(fills(&frame.display_list), vec![UNDER_COLOUR]);
    assert_eq!(fills(&frame.over_selection), vec![OVER_COLOUR]);
}

#[test]
fn on_a_host_that_leaves_the_selection_to_the_app_every_view_draws_in_one_list() {
    let (mut app, _) = started_screens(false);

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(fills(&frame.display_list), vec![UNDER_COLOUR, OVER_COLOUR]);
    assert_eq!(frame.over_selection, DisplayList::new());
}

#[test]
fn the_platform_s_paste_control_is_the_one_its_place_in_the_views_gives() {
    let (mut app, _) = started_screens(false);

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(frame.paste_control, Some(PASTE_CONTROL));
}

#[test]
fn an_event_no_wrapped_control_takes_is_ignored() {
    let (mut app, _) = started_screens(false);

    let outcome = app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Move, 50.0, 50.0)),
    ));

    assert_eq!(outcome, EventOutcome::Ignored);
}

struct InputSettler;

impl WrappedControl for InputSettler {
    fn handle_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        matches!(event.kind, HostEventKind::Pointer(_)).then_some(EventOutcome::Ignored)
    }

    fn draw(&mut self, _: &mut DisplayList) {}

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}
}

fn counter_under_a_settler(values: &ScreenValues) -> View<NoAction> {
    column((
        column(())
            .style(whole_area())
            .draw_from(values.presses, draw_press_marks),
        wrapped(
            "under",
            PressCounter {
                screens: values.screens.get(),
                colour: UNDER_COLOUR,
            },
        )
        .style(whole_area()),
        wrapped("settler", InputSettler).style(whole_area()),
    ))
}

#[test]
fn an_event_a_wrapped_control_settles_unused_reaches_no_control_under_it() {
    set_time_limit_clock(stopped_clock);
    let screens = Rc::new(RefCell::new(Screens::default()));
    let mut app = KitApp::new(KitParts {
        model: Rc::clone(&screens),
        make_values,
        stamp_values,
        root: counter_under_a_settler,
        apply,
        other_events: no_other_events,
        keeps_last_frame,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(100.0, 100.0), 1.0)),
    ));

    let outcome = app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 50.0, 50.0)),
    ));

    assert_eq!(outcome, EventOutcome::Ignored);
    assert_eq!(screens.borrow().presses, 0);
}

fn counter_alone(values: &ScreenValues) -> View<NoAction> {
    column((wrapped(
        "under",
        PressCounter {
            screens: values.screens.get(),
            colour: UNDER_COLOUR,
        },
    )
    .style(whole_area()),))
}

fn started_with_root(root: fn(&ScreenValues) -> View<NoAction>) -> ScreensApp {
    set_time_limit_clock(stopped_clock);
    let mut app = KitApp::new(KitParts {
        model: Rc::new(RefCell::new(Screens::default())),
        make_values,
        stamp_values,
        root,
        apply,
        other_events: no_other_events,
        keeps_last_frame,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(100.0, 100.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    let mut drained = Vec::new();
    app.drain_requests(&mut drained);
    app
}

fn requests_after_a_press(root: fn(&ScreenValues) -> View<NoAction>) -> Vec<HostRequest> {
    let mut app = started_with_root(root);
    press(&mut app, 10);
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
}

#[test]
fn a_changed_value_no_view_reads_asks_for_no_frame() {
    assert_eq!(requests_after_a_press(counter_alone), Vec::new());
}

#[test]
fn a_changed_value_a_view_reads_asks_for_a_frame() {
    assert_eq!(
        requests_after_a_press(marks_over_a_counter),
        vec![HostRequest::Frame]
    );
}

fn marks_over_a_counter(values: &ScreenValues) -> View<NoAction> {
    column((
        column(())
            .style(whole_area())
            .draw_from(values.presses, draw_press_marks),
        wrapped(
            "under",
            PressCounter {
                screens: values.screens.get(),
                colour: UNDER_COLOUR,
            },
        )
        .style(whole_area()),
    ))
}

fn marks_over_the_selection(values: &ScreenValues) -> View<NoAction> {
    column((
        wrapped(
            "under",
            PressCounter {
                screens: values.screens.get(),
                colour: UNDER_COLOUR,
            },
        )
        .style(whole_area()),
        column(())
            .style(whole_area())
            .draw_from(values.presses, draw_press_marks)
            .draws_over_selection(),
    ))
}

#[test]
fn the_item_check_leaves_out_a_view_over_the_selection_whose_value_changed_while_the_root_s_number_stayed()
 {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = KitApp::new(KitParts {
        model: Rc::new(RefCell::new(Screens::default())),
        make_values,
        stamp_values,
        root: marks_over_the_selection,
        apply,
        other_events: no_other_events,
        keeps_last_frame,
    });
    let mut host_state = state(Size::new(100.0, 100.0), 1.0);
    host_state.abilities.draws_selection = true;
    app.handle_event(at(0, HostEventKind::Started(host_state)));
    app.draw_frame(frame_at(0));

    press(&mut app, 10);
    let frame = app.draw_frame(frame_at(20));

    assert_eq!(fills(&frame.display_list), vec![UNDER_COLOUR]);
    assert_eq!(fills(&frame.over_selection), vec![PRESS_MARK]);
}
