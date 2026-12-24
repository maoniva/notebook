use host_contract::{App, InputOffset, InputRange, Key, NamedKey};
use interface_kit::{
    ControlId, KitApp, OverlayOfViews, Role, Style, TextFieldEvents, TextFieldLook, TextFieldShape,
    View, button, column, leaf, text_field,
};

use crate::leaf_platform_events::PlatformTaker;
use crate::support::{NoProps, WHOLE_AREA, click, text_input_requests};
use crate::view_tree::logged_app::{
    Log, Logged, Model, Values, focused, log_view, press_key, started_with_window_focus, tab,
};
use crate::view_tree::sized;

const FIELD: Style = sized(200.0, 28.0);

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
    column((field("overlay field"),)).style(WHOLE_AREA)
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
    click(&mut app, 10, 10.0, 10.0);
    app.text_input()
        .expect("the page's field lends its document")
        .replace_range(InputRange::default(), "a");
    let on_the_page = drained_text_input_requests(&mut app);
    click(&mut app, 20, 10.0, 10.0);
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
    click(&mut app, 10, 10.0, 10.0);
    click(&mut app, 20, 10.0, 40.0);
    let while_opening = drained_text_input_requests(&mut app);
    click(&mut app, 30, 10.0, 10.0);
    let in_the_overlay = drained_text_input_requests(&mut app);
    click(&mut app, 40, 10.0, 200.0);
    let once_closed = drained_text_input_requests(&mut app);

    assert_eq!(while_opening, ["start"]);
    assert_eq!(in_the_overlay, ["stop", "start"]);
    assert_eq!(once_closed, ["stop", "start"]);
    assert_eq!(focused(&app), vec![ControlId::new("page field", 0)]);
}

#[test]
fn closing_an_overlay_gives_the_focus_to_its_opener_when_no_text_input_was_held_before() {
    let mut app = started_with_window_focus(page_whose_button_opens_an_overlay);
    click(&mut app, 10, 10.0, 40.0);
    click(&mut app, 20, 10.0, 10.0);
    click(&mut app, 30, 10.0, 200.0);

    assert_eq!(focused(&app), vec![ControlId::new("opener", 0)]);
}

fn page_that_holds_its_own_text_input(values: &Values) -> View<Logged> {
    column((
        column((leaf("notes", PlatformTaker::holding_own_text_input()),))
            .named("text area")
            .describe(Role::TextArea, "Notes")
            .focused_at_start(),
        page_whose_button_opens_an_overlay(values).named("rest"),
    ))
    .named("root")
}

#[test]
fn a_view_around_a_leaf_with_text_input_of_its_own_has_the_focus_again_once_the_overlay_closes() {
    let mut app = started_with_window_focus(page_that_holds_its_own_text_input);
    let before = focused(&app);
    click(&mut app, 10, 10.0, 100.0);
    click(&mut app, 20, 10.0, 10.0);
    let in_the_overlay = focused(&app);
    click(&mut app, 30, 10.0, 200.0);

    assert_eq!(before, vec![ControlId::new("text area", 0)]);
    assert_eq!(in_the_overlay, vec![ControlId::new("overlay field", 0)]);
    assert_eq!(focused(&app), before);
}

fn is_open(log: &Log, opened: &'static str, closed: &'static str) -> bool {
    log.holds(&Logged::Pressed(opened))
        && !log.holds(&Logged::Pressed(closed))
        && !log.holds(&Logged::Pressed("shut both"))
}

fn lower_is_open(log: &Log) -> bool {
    is_open(log, "open lower", "shut lower")
}

fn upper_is_open(log: &Log) -> bool {
    is_open(log, "open upper", "shut upper")
}

fn field_over_button(
    field_name: &'static str,
    button_name: &'static str,
    pressed: &'static str,
) -> View<Logged> {
    column((
        field(field_name),
        button(button_name)
            .named(button_name)
            .style(FIELD)
            .describe(Role::Button, button_name)
            .on_press(Logged::Pressed(pressed)),
    ))
}

fn lower_overlay(_: NoProps) -> View<Logged> {
    field_over_button("lower field", "to upper", "open upper").style(WHOLE_AREA)
}

fn upper_overlay(_: NoProps) -> View<Logged> {
    field_over_button("upper field", "both", "shut both").style(WHOLE_AREA)
}

fn page_whose_overlays_lie_over_each_other(values: &Values) -> View<Logged> {
    column((
        field_over_button("page field", "to lower", "open lower")
            .named("lower opener")
            .overlay_of_views(
                values.log.map(lower_is_open),
                "lower overlay",
                NoProps,
                OverlayOfViews {
                    set_up: lower_overlay,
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

const FIELD_Y: f32 = 10.0;
const BUTTON_Y: f32 = 40.0;
const OUTSIDE_Y: f32 = 200.0;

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
    click(&mut app, 60, 10.0, OUTSIDE_Y);
    let once_the_upper_closed = focused(&app);
    click(&mut app, 70, 10.0, OUTSIDE_Y);

    assert_eq!(
        once_the_upper_closed,
        vec![ControlId::new("lower field", 0)]
    );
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
