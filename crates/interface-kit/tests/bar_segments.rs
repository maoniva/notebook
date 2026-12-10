use geometry::{Point, Rect, Size};
use host_contract::{
    App, Frame, HostEvent, HostEventKind, HostRequest, HostTime, Key, KeyEvent, KeyState,
    Modifiers, PointerPhase,
};
use interface_kit::{
    BarButtonContent, BarSegment, ControlState, DescribesControls, KitApp, KitParts, Role, Row,
    RowItem, Style, Theme, View, bar, bar_button, bar_divider, bar_segmented_control, column,
    shown_when, with_kit_fonts,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch};

use crate::bar_views::{fills_in, lettered};
use crate::support::{drawn, drawn_by_the_old_row, mouse};
use crate::view_tree::{at, frame_at, never_kept, state};

pub const SEGMENTS: [(&str, &str); 3] = [
    ("Large Heading", "T1"),
    ("Small Heading", "T2"),
    ("Body", "Aa"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Choose(Option<usize>),
    ToggleBar,
    ToggleFade,
    ShowChoosing(usize),
}

#[derive(Clone, Debug, PartialEq)]
struct Model {
    chosen: Option<usize>,
    bar_shown: bool,
    faded_away: bool,
    showing: u32,
}

#[derive(Clone, Copy)]
struct Values {
    chosen: Reactive<Option<usize>>,
    bar_shown: Reactive<bool>,
    faded_away: Reactive<bool>,
    showing: Reactive<u32>,
}

fn make_values(model: &Model) -> Values {
    Values {
        chosen: Reactive::new("chosen", model.chosen),
        bar_shown: Reactive::new("bar shown", model.bar_shown),
        faded_away: Reactive::new("bar faded away", model.faded_away),
        showing: Reactive::new("bar showing", model.showing),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.chosen.set(model.chosen);
    values.bar_shown.set(model.bar_shown);
    values.faded_away.set(model.faded_away);
    values.showing.set(model.showing);
}

const fn apply(mut model: Model, action: Action) -> Model {
    match action {
        Action::Choose(chosen) => model.chosen = chosen,
        Action::ToggleBar => model.bar_shown = !model.bar_shown,
        Action::ToggleFade => {
            model.faded_away = !model.faded_away;
            model.showing += 1;
        }
        Action::ShowChoosing(segment) => {
            model.faded_away = false;
            model.showing += 1;
            model.chosen = Some(segment);
        }
    }
    model
}

fn typed_actions(_: &Model, event: &HostEvent) -> Option<Action> {
    match &event.kind {
        HostEventKind::Key(KeyEvent {
            key: Key::Character(typed),
            ..
        }) => match typed.as_str() {
            "1" => Some(Action::Choose(Some(0))),
            "2" => Some(Action::Choose(Some(1))),
            "3" => Some(Action::Choose(Some(2))),
            "n" => Some(Action::Choose(None)),
            "b" => Some(Action::ToggleBar),
            "f" => Some(Action::ToggleFade),
            "s" => Some(Action::ShowChoosing(2)),
            _ => None,
        },
        _ => None,
    }
}

pub fn segment_button(label: &str, text: &str) -> BarButtonContent {
    with_kit_fonts(|fonts| BarButtonContent::segment(fonts, label, text, &Theme::LIGHT))
}

fn segments() -> Vec<BarSegment<Action>> {
    let names = ["large segment", "small segment", "body segment"];
    SEGMENTS
        .iter()
        .zip(names)
        .enumerate()
        .map(|(index, ((label, text), name))| BarSegment {
            name,
            content: segment_button(label, text),
            action: Action::Choose(Some(index)),
        })
        .collect()
}

fn bar_of_segments(values: Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        values
            .faded_away
            .map(|faded_away| if *faded_away { 0 } else { u8::MAX }),
        vec![
            bar_button("b button", Theme::LIGHT, lettered("B"), false, true),
            bar_segmented_control(Theme::LIGHT, values.chosen, values.showing, segments()),
            bar_divider(Theme::LIGHT),
            bar_button("i button", Theme::LIGHT, lettered("I"), false, true),
        ],
    )
}

fn root(values: &Values) -> View<Action> {
    column((shown_when(
        values.bar_shown,
        "bar of segments",
        *values,
        bar_of_segments,
    )
    .style(Style {
        grow: 1.0,
        ..Style::COLUMN
    }),))
}

type SegmentsApp = KitApp<Model, Values, Action>;

fn app_with(chosen: Option<usize>) -> SegmentsApp {
    app_showing(root, chosen)
}

fn app_showing(root: fn(&Values) -> View<Action>, chosen: Option<usize>) -> SegmentsApp {
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            chosen,
            bar_shown: true,
            faded_away: false,
            showing: 0,
        },
        make_values,
        stamp_values,
        root,
        apply,
        other_events: typed_actions,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(400.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

pub fn type_at(app: &mut impl App, millis: u64, letter: &str) {
    app.handle_event(at(
        millis,
        HostEventKind::Key(KeyEvent {
            key: Key::Character(letter.to_owned()),
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
            text: None,
        }),
    ));
}

fn old_row(chosen: Option<usize>) -> Row {
    let mut items = vec![RowItem::Control(lettered("B").into())];
    items.extend(
        SEGMENTS
            .iter()
            .map(|(label, text)| RowItem::Control(segment_button(label, text).into())),
    );
    items.push(RowItem::Divider);
    items.push(RowItem::Control(lettered("I").into()));
    let mut row = Row::of_items(items, Theme::LIGHT);
    row.place_at(Point::new(100.0, 50.0));
    choose_in(&mut row, chosen, 0);
    row
}

fn choose_in(row: &mut Row, chosen: Option<usize>, millis: u64) {
    advance(row, millis);
    for index in 0..3 {
        row.set_on(index + 1, chosen == Some(index));
    }
    row.slide_segment_choices();
}

fn advance(row: &mut Row, millis: u64) {
    row.advance(HostTime(std::time::Duration::from_millis(millis)));
}

fn raised(frame: &Frame) -> Vec<Rect> {
    fills_in(frame, Theme::LIGHT.segment_on_fill)
}

const fn raised_at(left: f32) -> Rect {
    Rect::new(Point::new(left, 58.0), Size::new(26.0, 20.0))
}

fn asks_for_a_frame_after_drawing(app: &mut SegmentsApp, millis: u64) -> bool {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    app.draw_frame(frame_at(millis));
    requests.clear();
    app.drain_requests(&mut requests);
    requests.contains(&HostRequest::Frame)
}

fn same_as_the_old_row(app: &mut SegmentsApp, row: &mut Row, millis: u64) {
    advance(row, millis);
    let items = drawn(&app.draw_frame(frame_at(millis)));
    assert_eq!(items, drawn_by_the_old_row(row), "at {millis} ms");
}

#[test]
fn a_bar_with_a_segmented_control_draws_as_the_old_row_of_the_same_items_draws() {
    for chosen in [None, Some(0), Some(2)] {
        let mut app = app_with(chosen);

        same_as_the_old_row(&mut app, &mut old_row(chosen), 0);
    }
}

fn bar_of_segments_alone(values: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        vec![bar_segmented_control(
            Theme::LIGHT,
            values.chosen,
            0,
            segments(),
        )],
    )
}

#[test]
fn a_segmented_control_alone_on_its_bar_draws_as_the_old_row_s() {
    let mut app = app_showing(bar_of_segments_alone, Some(1));
    let mut row = Row::new(
        SEGMENTS
            .iter()
            .map(|(label, text)| segment_button(label, text).into())
            .collect(),
        Theme::LIGHT,
    );
    row.place_at(Point::new(100.0, 50.0));
    row.set_on(1, true);

    same_as_the_old_row(&mut app, &mut row, 0);
}

#[test]
fn an_index_past_the_last_segment_chooses_none() {
    let mut app = app_with(Some(3));

    assert_eq!(raised(&app.draw_frame(frame_at(10))), Vec::new());
}

#[test]
fn a_fill_raised_at_once_is_in_place_in_a_frame_timed_before_the_choice() {
    let mut app = app_with(None);

    type_at(&mut app, 1000, "3");

    assert_eq!(
        raised(&app.draw_frame(frame_at(990))),
        vec![raised_at(198.0)]
    );
}

#[test]
fn a_hovered_and_a_held_segment_draw_as_the_old_row_s() {
    let mut app = app_with(Some(0));
    let mut row = old_row(Some(0));
    for (millis, phase, x) in [
        (10, PointerPhase::Move, 151.0),
        (20, PointerPhase::Down, 151.0),
        (30, PointerPhase::Up, 151.0),
        (40, PointerPhase::Move, 181.0),
        (50, PointerPhase::Down, 181.0),
        (60, PointerPhase::Move, 300.0),
    ] {
        app.handle_event(at(millis, HostEventKind::Pointer(mouse(phase, x, 68.0))));
        row.handle_pointer(&mouse(phase, x, 68.0));
        same_as_the_old_row(&mut app, &mut row, millis);
    }
}

#[test]
fn the_raised_fill_slides_to_a_newly_chosen_segment_at_the_old_row_s_places() {
    let mut app = app_with(Some(0));
    let mut row = old_row(Some(0));
    let slid = |app: &mut SegmentsApp, millis| raised(&app.draw_frame(frame_at(millis)));

    type_at(&mut app, 1000, "3");
    choose_in(&mut row, Some(2), 1000);
    assert_eq!(slid(&mut app, 1000), vec![raised_at(138.0)]);
    for millis in [1037, 1080] {
        same_as_the_old_row(&mut app, &mut row, millis);
    }
    assert_eq!(slid(&mut app, 1110), vec![raised_at(190.5)]);

    type_at(&mut app, 1110, "2");
    choose_in(&mut row, Some(1), 1110);
    for millis in [1110, 1150] {
        same_as_the_old_row(&mut app, &mut row, millis);
    }
    assert_eq!(slid(&mut app, 1220), vec![raised_at(170.8125)]);
    assert_eq!(slid(&mut app, 1330), vec![raised_at(168.0)]);
    same_as_the_old_row(&mut app, &mut row, 2000);
}

#[test]
fn a_slide_draws_only_the_raised_fill_again_and_asks_for_frames_only_while_it_moves() {
    let mut app = app_with(Some(0));
    assert!(!asks_for_a_frame_after_drawing(&mut app, 900));

    type_at(&mut app, 1000, "3");
    assert!(asks_for_a_frame_after_drawing(&mut app, 1000));
    assert!(asks_for_a_frame_after_drawing(&mut app, 1219));
    assert_eq!(app.drawn_again(), ["raised fill"]);
    assert!(!asks_for_a_frame_after_drawing(&mut app, 1220));
    assert_eq!(app.drawn_again(), ["raised fill"]);
    assert!(!asks_for_a_frame_after_drawing(&mut app, 1300));
    assert_eq!(app.drawn_again(), &[] as &[String]);
}

#[test]
fn a_segment_chosen_with_none_chosen_before_is_raised_at_once() {
    let mut app = app_with(Some(0));

    type_at(&mut app, 1000, "n");
    assert_eq!(raised(&app.draw_frame(frame_at(1000))), Vec::new());
    type_at(&mut app, 1100, "3");
    assert_eq!(
        raised(&app.draw_frame(frame_at(1100))),
        vec![raised_at(198.0)]
    );
    assert!(!asks_for_a_frame_after_drawing(&mut app, 1110));

    type_at(&mut app, 2000, "1");
    app.draw_frame(frame_at(2000));
    assert_eq!(
        raised(&app.draw_frame(frame_at(2110))),
        vec![raised_at(145.5)]
    );
}

#[test]
fn a_control_shown_afresh_raises_its_chosen_segment_at_once() {
    let mut app = app_with(Some(0));

    type_at(&mut app, 1000, "b");
    app.draw_frame(frame_at(1000));
    type_at(&mut app, 1100, "3");
    app.draw_frame(frame_at(1100));
    type_at(&mut app, 1200, "b");

    assert_eq!(
        raised(&app.draw_frame(frame_at(1200))),
        vec![raised_at(198.0)]
    );
    assert!(!asks_for_a_frame_after_drawing(&mut app, 1210));
}

#[test]
fn a_mounted_control_shown_again_raises_the_segment_chosen_as_it_is_shown_at_once() {
    let mut app = app_with(Some(0));
    app.draw_frame(frame_at(900));

    type_at(&mut app, 1000, "f");
    type_at(&mut app, 1200, "s");

    assert_eq!(
        raised(&app.draw_frame(frame_at(1200))),
        vec![raised_at(198.0)]
    );
    assert!(!asks_for_a_frame_after_drawing(&mut app, 1210));

    type_at(&mut app, 2000, "1");
    app.draw_frame(frame_at(2000));
    assert_eq!(
        raised(&app.draw_frame(frame_at(2110))),
        vec![raised_at(145.5)]
    );
}

#[test]
fn a_mounted_control_shown_again_raises_the_segment_chosen_while_it_was_hidden_at_once() {
    let mut app = app_with(Some(0));

    type_at(&mut app, 1000, "f");
    app.draw_frame(frame_at(1000));
    type_at(&mut app, 1100, "3");
    app.draw_frame(frame_at(1100));
    type_at(&mut app, 1110, "f");

    assert_eq!(
        raised(&app.draw_frame(frame_at(1110))),
        vec![raised_at(198.0)]
    );
    assert!(!asks_for_a_frame_after_drawing(&mut app, 1120));
}

#[test]
fn a_control_shown_again_mid_slide_ends_the_slide_at_once() {
    let mut app = app_with(Some(0));

    type_at(&mut app, 1000, "3");
    app.draw_frame(frame_at(1000));
    app.draw_frame(frame_at(1037));
    type_at(&mut app, 1040, "s");

    assert_eq!(
        raised(&app.draw_frame(frame_at(1040))),
        vec![raised_at(198.0)]
    );
    assert!(!asks_for_a_frame_after_drawing(&mut app, 1050));
}

fn described_segments(app: &SegmentsApp) -> Vec<(String, Rect, bool)> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .filter(|control| control.role == Role::Segment)
        .map(|control| {
            (
                control.label.clone(),
                control.rect,
                control.states.contains(ControlState::On),
            )
        })
        .collect()
}

#[test]
fn a_segment_let_go_over_sends_its_action_and_is_described_on_while_chosen() {
    let mut app = app_with(Some(0));
    let segment = |label: &str, left, on| {
        let rect = Rect::new(Point::new(left, 55.0), Size::new(30.0, 26.0));
        (label.to_owned(), rect, on)
    };

    for (millis, phase) in [(10, PointerPhase::Down), (20, PointerPhase::Up)] {
        assert_eq!(
            described_segments(&app),
            vec![
                segment("Large Heading", 136.0, true),
                segment("Small Heading", 166.0, false),
                segment("Body", 196.0, false),
            ]
        );
        app.handle_event(at(
            millis,
            HostEventKind::Pointer(mouse(phase, 211.0, 68.0)),
        ));
        app.draw_frame(frame_at(millis));
    }

    assert_eq!(
        described_segments(&app),
        vec![
            segment("Large Heading", 136.0, false),
            segment("Small Heading", 166.0, false),
            segment("Body", 196.0, true),
        ]
    );
}
