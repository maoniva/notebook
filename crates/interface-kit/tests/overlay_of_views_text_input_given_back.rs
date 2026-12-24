use host_contract::{
    App, Haptics, HostEventKind, HostRequest, InputOffset, InputRange, Key, NamedKey,
    TextInputRequest,
};
use interface_kit::{
    ControlId, KitApp, OverlayOfViews, Style, TextFieldEvents, TextFieldLook, TextFieldShape, View,
    column, text_field,
};

use crate::support::{NoProps, WHOLE_AREA, click};
use crate::view_tree::logged_app::{
    Log, Logged, Model, Values, focused, log_view, press_key, started,
};
use crate::view_tree::{at, sized};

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

const fn open_after_an_edit_until_the_next_action(log: &Log) -> bool {
    log.len() == 1
}

fn page_whose_field_opens_an_overlay(values: &Values) -> View<Logged> {
    column((
        field("page field").overlay_of_views(
            values.log.map(open_after_an_edit_until_the_next_action),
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

fn text_input_requests(app: &mut KitApp<Model, Values, Logged>) -> Vec<&'static str> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
        .iter()
        .filter_map(|request| match request {
            HostRequest::TextInput(TextInputRequest::Start { .. }) => Some("start"),
            HostRequest::TextInput(TextInputRequest::Stop) => Some("stop"),
            _ => None,
        })
        .collect()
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
    let mut app = started(page_whose_field_opens_an_overlay, Haptics::NotPlayed);
    app.handle_event(at(1, HostEventKind::WindowFocus(true)));
    click(&mut app, 10, 10.0, 10.0);
    app.text_input()
        .expect("the page's field lends its document")
        .replace_range(InputRange::default(), "a");
    let on_the_page = text_input_requests(&mut app);
    click(&mut app, 20, 10.0, 10.0);
    let focused_in_the_overlay = focused(&app);
    let in_the_overlay = text_input_requests(&mut app);
    press_key(&mut app, 30, Key::Named(NamedKey::Escape));
    let once_closed = text_input_requests(&mut app);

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
