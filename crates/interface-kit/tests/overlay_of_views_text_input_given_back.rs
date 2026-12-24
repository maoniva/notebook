use host_contract::{App, InputOffset, InputRange, Key, NamedKey};
use interface_kit::{
    ControlId, KitApp, OverlayOfViews, Role, Style, TextFieldEvents, TextFieldLook, TextFieldShape,
    View, button, column, leaf, text_field,
};

use crate::leaf_platform_events::PlatformTaker;
use crate::support::{NoProps, WHOLE_AREA, click, text_input_requests};
use crate::view_tree::logged_app::{
    Log, Logged, Model, Values, focused, log_view, press_key, started_with_window_focus,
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
