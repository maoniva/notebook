use std::cell::Cell;

use drawing::DisplayList;
use geometry::Size;
use host_contract::{App, InputOffset, InputRange, Key, NamedKey};
use interface_kit::{
    ControlId, DrawContext, KitApp, Leaf, OverlayOfViews, Role, Style, TextFieldEvents,
    TextFieldLook, TextFieldShape, View, ViewsSeen, button, column, leaf, shown_when, text_field,
};

use crate::support::{NoProps, click, text_input_requests};
use crate::view_tree::logged_app::{
    Log, Logged, Model, Values, described_button, focused, log_view, press_key,
    started_with_window_focus, tab,
};
use crate::view_tree::{frame_at, sized};

const FIELD: Style = sized(200.0, 28.0);

const FIELD_Y: f32 = 10.0;
const BUTTON_Y: f32 = 40.0;
const SECOND_BUTTON_Y: f32 = 70.0;
const OUTSIDE_Y: f32 = 200.0;

fn field(name: &'static str) -> View<Logged> {
    text_field(
        name,
        name,
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: String::new(),
        },
        TextFieldEvents {
            edited: Logged::Pasted,
            finished: |_| Logged::Field("finished"),
        },
    )
    .style(FIELD)
}

fn overlay_with_a_field(_: NoProps) -> View<Logged> {
    column((field("overlay field"),)).style(Style::WHOLE_AREA)
}

const fn open_from_the_first_action_to_the_second(log: &Log) -> bool {
    log.len() == 1
}

fn page_whose_field_opens_an_overlay(values: &Values) -> View<Logged> {
    column((
        field("page field").overlay_of_views(
            values.log.map(open_from_the_first_action_to_the_second),
            "overlay",
            NoProps,
            OverlayOfViews {
                set_up: overlay_with_a_field,
                close: Logged::Pressed("shut"),
            },
        ),
        log_view(values),
    ))
    .named("root")
}

fn drained_text_input_requests(app: &mut KitApp<Model, Values, Logged>) -> Vec<&'static str> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    text_input_requests(&requests)
}

const FIRST_LETTER: InputRange = InputRange {
    start: InputOffset(0),
    end: InputOffset(1),
};

fn first_letter_typed(app: &mut KitApp<Model, Values, Logged>) -> String {
    app.text_input()
        .expect("a field lends its document")
        .text_in_range(FIRST_LETTER)
}

#[test]
fn a_page_s_field_that_opened_an_overlay_has_the_text_input_again_once_the_overlay_closes() {
    let mut app = started_with_window_focus(page_whose_field_opens_an_overlay);
    click(&mut app, 10, 10.0, FIELD_Y);
    app.text_input()
        .expect("the page's field lends its document")
        .replace_range(InputRange::default(), "a");
    let on_the_page = drained_text_input_requests(&mut app);
    click(&mut app, 20, 10.0, FIELD_Y);
    let focused_in_the_overlay = focused(&app);
    let in_the_overlay = drained_text_input_requests(&mut app);
    press_key(&mut app, 30, Key::Named(NamedKey::Escape));
    let once_closed = drained_text_input_requests(&mut app);

    assert_eq!(on_the_page, ["start"]);
    assert_eq!(
        focused_in_the_overlay,
        vec![ControlId::new("overlay field", 0)]
    );
    assert_eq!(in_the_overlay, ["stop", "start"]);
    assert_eq!(once_closed, ["stop", "start"]);
    assert_eq!(focused(&app), vec![ControlId::new("page field", 0)]);
    assert_eq!(first_letter_typed(&mut app), "a");
}

fn page_whose_button_opens_an_overlay(values: &Values) -> View<Logged> {
    column((
        field("page field"),
        button("Open")
            .named("opener")
            .style(FIELD)
            .describe(Role::Button, "Open")
            .on_press(Logged::Pressed("open"))
            .overlay_of_views(
                values.log.map(open_from_the_first_action_to_the_second),
                "overlay",
                NoProps,
                OverlayOfViews {
                    set_up: overlay_with_a_field,
                    close: Logged::Pressed("shut"),
                },
            ),
        log_view(values),
    ))
    .named("root")
}

#[test]
fn a_page_s_field_has_the_text_input_again_once_an_overlay_another_view_opened_closes() {
    let mut app = started_with_window_focus(page_whose_button_opens_an_overlay);
    click(&mut app, 10, 10.0, FIELD_Y);
    click(&mut app, 20, 10.0, BUTTON_Y);
    let while_opening = drained_text_input_requests(&mut app);
    click(&mut app, 30, 10.0, FIELD_Y);
    let in_the_overlay = drained_text_input_requests(&mut app);
    click(&mut app, 40, 10.0, OUTSIDE_Y);
    let once_closed = drained_text_input_requests(&mut app);

    assert_eq!(while_opening, ["start"]);
    assert_eq!(in_the_overlay, ["stop", "start"]);
    assert_eq!(once_closed, ["stop", "start"]);
    assert_eq!(focused(&app), vec![ControlId::new("page field", 0)]);
}

#[test]
fn closing_an_overlay_gives_the_focus_to_its_opener_when_no_text_input_was_held_before() {
    let mut app = started_with_window_focus(page_whose_button_opens_an_overlay);
    click(&mut app, 10, 10.0, BUTTON_Y);
    click(&mut app, 20, 10.0, FIELD_Y);
    click(&mut app, 30, 10.0, OUTSIDE_Y);

    assert_eq!(focused(&app), vec![ControlId::new("opener", 0)]);
}

const TEXT_AREA: ControlId = ControlId::new("text area", 0);

#[derive(Default)]
struct HoldsTextInputWhileTheTextAreaIsFocused {
    holds: Cell<bool>,
}

impl Leaf<Logged> for HoldsTextInputWhileTheTextAreaIsFocused {
    fn measure(&self) -> Size {
        Size::new(100.0, 60.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn holds_own_text_input(&self) -> bool {
        self.holds.get()
    }

    fn follows_views(&self) -> bool {
        true
    }

    fn follow_views(&self, views: &ViewsSeen) {
        self.holds.set(views.focus.focused == TEXT_AREA);
    }
}

fn page_that_holds_its_own_text_input(values: &Values) -> View<Logged> {
    column((
        column((leaf(
            "notes",
            HoldsTextInputWhileTheTextAreaIsFocused::default(),
        ),))
        .named("text area")
        .describe(Role::TextArea, "Notes")
        .focused_at_start(),
        page_whose_button_opens_an_overlay(values).named("rest"),
    ))
    .named("root")
}

#[test]
fn a_view_around_a_leaf_that_held_its_own_text_input_has_the_focus_again_once_the_overlay_closes() {
    let mut app = started_with_window_focus(page_that_holds_its_own_text_input);
    let before = focused(&app);
    click(&mut app, 10, 10.0, 100.0);
    click(&mut app, 20, 10.0, FIELD_Y);
    let in_the_overlay = focused(&app);
    click(&mut app, 30, 10.0, OUTSIDE_Y);

    assert_eq!(before, vec![ControlId::new("text area", 0)]);
    assert_eq!(in_the_overlay, vec![ControlId::new("overlay field", 0)]);
    assert_eq!(focused(&app), before);
}

#[test]
fn a_leaf_that_held_its_own_text_input_has_it_again_once_an_overlay_entered_by_tab_closes() {
    let mut app = started_with_window_focus(page_that_holds_its_own_text_input);
    let before = focused(&app);
    click(&mut app, 10, 10.0, 100.0);
    press_key(&mut app, 20, tab());
    let in_the_overlay = focused(&app);
    click(&mut app, 30, 10.0, OUTSIDE_Y);

    assert_eq!(before, vec![ControlId::new("text area", 0)]);
    assert_eq!(in_the_overlay, vec![ControlId::new("overlay field", 0)]);
    assert_eq!(focused(&app), vec![ControlId::new("text area", 0)]);
}

fn lower_is_open(log: &Log) -> bool {
    log.pressed_since("open lower", "shut lower") && !log.holds(&Logged::Pressed("shut both"))
}

fn upper_is_open(log: &Log) -> bool {
    log.pressed_since("open upper", "shut upper") && !log.holds(&Logged::Pressed("shut both"))
}

fn lower_overlay(_: Values) -> View<Logged> {
    column((
        field("lower field"),
        described_button("to upper", "open upper", FIELD),
    ))
    .style(Style::WHOLE_AREA)
}

fn has_not_opened_the_upper(log: &Log) -> bool {
    !log.holds(&Logged::Pressed("open upper"))
}

fn button_to_the_upper_disabled_once_it_opened(values: Values) -> View<Logged> {
    described_button("to upper", "open upper", FIELD)
        .enabled_from(values.log.map(has_not_opened_the_upper))
}

fn lower_overlay_whose_button_is_disabled_as_the_upper_opens(values: Values) -> View<Logged> {
    column((
        field("lower field"),
        button_to_the_upper_disabled_once_it_opened(values),
    ))
    .style(Style::WHOLE_AREA)
}

fn lower_overlay_left_with_no_stop_as_the_upper_opens(values: Values) -> View<Logged> {
    column((button_to_the_upper_disabled_once_it_opened(values),)).style(Style::WHOLE_AREA)
}

fn lower_overlay_whose_field_goes_as_the_upper_opens(values: Values) -> View<Logged> {
    column((
        described_button("to upper", "open upper", FIELD),
        shown_when(
            values.log.map(has_not_opened_the_upper),
            "lower field shown",
            NoProps,
            |_| field("lower field"),
        ),
    ))
    .style(Style::WHOLE_AREA)
}

fn upper_overlay(_: NoProps) -> View<Logged> {
    column((
        field("upper field"),
        described_button("both", "shut both", FIELD),
        described_button("lower alone", "shut lower", FIELD),
    ))
    .style(Style::WHOLE_AREA)
}

fn page_whose_overlays_lie_over_each_other(values: &Values) -> View<Logged> {
    page_with_two_overlays(values, lower_overlay)
}

fn page_whose_lower_overlay_loses_its_field(values: &Values) -> View<Logged> {
    page_with_two_overlays(values, lower_overlay_whose_field_goes_as_the_upper_opens)
}

fn page_whose_lower_overlay_s_button_is_disabled(values: &Values) -> View<Logged> {
    page_with_two_overlays(
        values,
        lower_overlay_whose_button_is_disabled_as_the_upper_opens,
    )
}

fn page_whose_lower_overlay_is_left_with_no_stop(values: &Values) -> View<Logged> {
    page_with_two_overlays(values, lower_overlay_left_with_no_stop_as_the_upper_opens)
}

fn page_with_two_overlays(values: &Values, lower: fn(Values) -> View<Logged>) -> View<Logged> {
    column((
        column((
            field("page field"),
            described_button("to lower", "open lower", FIELD),
        ))
        .named("lower opener")
        .overlay_of_views(
            values.log.map(lower_is_open),
            "lower overlay",
            *values,
            OverlayOfViews {
                set_up: lower,
                close: Logged::Pressed("shut lower"),
            },
        ),
        column(()).named("upper opener").overlay_of_views(
            values.log.map(upper_is_open),
            "upper overlay",
            NoProps,
            OverlayOfViews {
                set_up: upper_overlay,
                close: Logged::Pressed("shut upper"),
            },
        ),
        log_view(values),
    ))
    .named("root")
}

fn started_with_the_focus_in_the_upper_overlay() -> KitApp<Model, Values, Logged> {
    let mut app = started_with_window_focus(page_whose_overlays_lie_over_each_other);
    for (millis, y) in [
        (10, FIELD_Y),
        (20, BUTTON_Y),
        (30, FIELD_Y),
        (40, BUTTON_Y),
        (50, FIELD_Y),
    ] {
        click(&mut app, millis, 10.0, y);
    }
    assert_eq!(focused(&app), vec![ControlId::new("upper field", 0)]);
    app
}

#[test]
fn overlays_closed_one_by_one_each_give_the_text_input_back_to_the_field_that_had_it_before() {
    let mut app = started_with_the_focus_in_the_upper_overlay();
    drained_text_input_requests(&mut app);
    click(&mut app, 60, 10.0, OUTSIDE_Y);
    let once_the_upper_closed = focused(&app);
    let requests_once_the_upper_closed = drained_text_input_requests(&mut app);
    click(&mut app, 70, 10.0, OUTSIDE_Y);

    assert_eq!(
        once_the_upper_closed,
        vec![ControlId::new("lower field", 0)]
    );
    assert_eq!(requests_once_the_upper_closed, ["stop", "start"]);
    assert_eq!(focused(&app), vec![ControlId::new("page field", 0)]);
}

#[test]
fn overlays_closed_together_give_the_text_input_back_to_the_page_s_field() {
    let mut app = started_with_the_focus_in_the_upper_overlay();
    click(&mut app, 60, 10.0, BUTTON_Y);

    assert_eq!(focused(&app), vec![ControlId::new("page field", 0)]);
}

#[test]
fn the_text_input_stops_on_a_button_of_the_overlay_and_starts_on_the_field_before_once_it_closes() {
    let mut app = started_with_the_focus_in_the_upper_overlay();
    drained_text_input_requests(&mut app);
    press_key(&mut app, 60, tab());
    let on_the_button = drained_text_input_requests(&mut app);
    click(&mut app, 70, 10.0, OUTSIDE_Y);

    assert_eq!(on_the_button, ["stop"]);
    assert_eq!(drained_text_input_requests(&mut app), ["start"]);
}

#[test]
fn the_upper_overlay_gives_the_text_input_back_to_the_page_s_field_when_the_lower_closed_first() {
    let mut app = started_with_the_focus_in_the_upper_overlay();
    click(&mut app, 60, 10.0, SECOND_BUTTON_Y);
    let once_the_lower_closed = focused(&app);
    click(&mut app, 70, 10.0, OUTSIDE_Y);

    assert_eq!(
        once_the_lower_closed,
        vec![ControlId::new("upper field", 0)]
    );
    assert_eq!(focused(&app), vec![ControlId::new("page field", 0)]);
}

#[test]
fn an_overlay_entered_from_a_button_of_the_one_under_it_gives_the_focus_back_to_that_button() {
    let mut app = started_with_window_focus(page_whose_overlays_lie_over_each_other);
    click(&mut app, 10, 10.0, FIELD_Y);
    click(&mut app, 20, 10.0, BUTTON_Y);
    click(&mut app, 30, 10.0, FIELD_Y);
    press_key(&mut app, 40, tab());
    press_key(&mut app, 50, Key::Named(NamedKey::Enter));
    press_key(&mut app, 60, tab());
    press_key(&mut app, 65, tab());
    let in_the_upper = focused(&app);
    press_key(&mut app, 70, Key::Named(NamedKey::Escape));
    let once_the_upper_closed = focused(&app);
    drained_text_input_requests(&mut app);
    press_key(&mut app, 80, Key::Named(NamedKey::Escape));

    assert_eq!(in_the_upper, vec![ControlId::new("both", 0)]);
    assert_eq!(once_the_upper_closed, vec![ControlId::new("to upper", 0)]);
    assert_eq!(focused(&app), vec![ControlId::new("page field", 0)]);
    assert_eq!(drained_text_input_requests(&mut app), ["start"]);
}

#[test]
fn an_overlay_entered_from_a_field_that_went_gives_the_focus_to_the_first_control_of_the_one_under_it()
 {
    let mut app = started_with_window_focus(page_whose_lower_overlay_loses_its_field);
    click(&mut app, 10, 10.0, FIELD_Y);
    click(&mut app, 20, 10.0, BUTTON_Y);
    click(&mut app, 30, 10.0, BUTTON_Y);
    let in_the_lower = focused(&app);
    click(&mut app, 40, 10.0, FIELD_Y);
    click(&mut app, 50, 10.0, FIELD_Y);
    let in_the_upper = focused(&app);
    click(&mut app, 60, 10.0, OUTSIDE_Y);
    let once_the_upper_closed = focused(&app);
    click(&mut app, 70, 10.0, OUTSIDE_Y);

    assert_eq!(in_the_lower, vec![ControlId::new("lower field", 0)]);
    assert_eq!(in_the_upper, vec![ControlId::new("upper field", 0)]);
    assert_eq!(once_the_upper_closed, vec![ControlId::new("to upper", 0)]);
    assert_eq!(focused(&app), vec![ControlId::new("page field", 0)]);
}

#[test]
fn an_overlay_entered_from_a_button_since_disabled_gives_the_focus_to_the_first_control_under_it() {
    let mut app = started_with_window_focus(page_whose_lower_overlay_s_button_is_disabled);
    click(&mut app, 10, 10.0, BUTTON_Y);
    press_key(&mut app, 20, tab());
    press_key(&mut app, 30, tab());
    let in_the_lower = focused(&app);
    press_key(&mut app, 40, Key::Named(NamedKey::Enter));
    app.draw_frame(frame_at(45));
    press_key(&mut app, 50, tab());
    let in_the_upper = focused(&app);
    click(&mut app, 60, 10.0, OUTSIDE_Y);

    assert_eq!(in_the_lower, vec![ControlId::new("to upper", 0)]);
    assert_eq!(in_the_upper, vec![ControlId::new("upper field", 0)]);
    assert_eq!(focused(&app), vec![ControlId::new("lower field", 0)]);
}

#[test]
fn closing_an_overlay_over_one_with_no_stop_gives_the_focus_to_no_control_under_that_one() {
    let mut app = started_with_window_focus(page_whose_lower_overlay_is_left_with_no_stop);
    click(&mut app, 10, 10.0, FIELD_Y);
    click(&mut app, 20, 10.0, BUTTON_Y);
    click(&mut app, 30, 10.0, FIELD_Y);
    click(&mut app, 40, 10.0, FIELD_Y);
    let in_the_upper = focused(&app);
    drained_text_input_requests(&mut app);
    click(&mut app, 50, 10.0, OUTSIDE_Y);

    assert_eq!(in_the_upper, vec![ControlId::new("upper field", 0)]);
    assert_eq!(focused(&app), vec![]);
    assert_eq!(drained_text_input_requests(&mut app), ["stop"]);
}

#[test]
fn an_overlay_entered_twice_gives_the_focus_back_to_the_control_it_came_from_the_second_time() {
    let mut app = started_with_window_focus(page_whose_overlays_lie_over_each_other);
    for (millis, y) in [
        (10, FIELD_Y),
        (20, BUTTON_Y),
        (30, BUTTON_Y),
        (40, FIELD_Y),
        (50, OUTSIDE_Y),
    ] {
        click(&mut app, millis, 10.0, y);
    }
    let once_closed_first = focused(&app);
    press_key(&mut app, 60, tab());
    press_key(&mut app, 70, Key::Named(NamedKey::Enter));
    app.draw_frame(frame_at(75));
    click(&mut app, 80, 10.0, FIELD_Y);
    let in_the_upper_again = focused(&app);
    click(&mut app, 90, 10.0, OUTSIDE_Y);
    let once_closed_again = focused(&app);
    click(&mut app, 100, 10.0, OUTSIDE_Y);

    assert_eq!(once_closed_first, vec![ControlId::new("lower field", 0)]);
    assert_eq!(in_the_upper_again, vec![ControlId::new("upper field", 0)]);
    assert_eq!(once_closed_again, vec![ControlId::new("to upper", 0)]);
    assert_eq!(focused(&app), vec![ControlId::new("page field", 0)]);
}
