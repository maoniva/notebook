use geometry::Size;
use host_contract::{
    App, HostEventKind, HostRequest, InputOffset, InputRange, Key, KeyEvent, KeyState, Modifiers,
    NamedKey, PointerPhase, TextInputRequest,
};
use interface_kit::{
    ControlId, DescribesControls, FieldEnd, KitApp, KitParts, Role, Style, TextFieldEvents,
    TextFieldLook, TextFieldShape, View, column, row, text_field,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::mouse;
use crate::view_tree::{at, frame_at, sized, state, stopped_clock};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldsAction {
    FirstEdited(String),
    SecondEdited(String),
    Finished,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldsModel {
    edits: Vec<FieldsAction>,
}

fn apply(mut model: FieldsModel, action: FieldsAction) -> FieldsModel {
    model.edits.push(action);
    model
}

const fn finished(_: FieldEnd) -> FieldsAction {
    FieldsAction::Finished
}

fn look() -> TextFieldLook {
    TextFieldLook {
        shape: TextFieldShape::Rounded,
        leading: None,
        placeholder: "Untitled".to_owned(),
    }
}

fn edits_words(edits: &[FieldsAction]) -> String {
    edits
        .iter()
        .map(|edit| format!("{edit:?}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn two_fields(edits: Reactive<String>) -> View<FieldsAction> {
    column((
        row((
            text_field(
                "first field",
                "First",
                look(),
                TextFieldEvents {
                    edited: FieldsAction::FirstEdited,
                    finished,
                },
            )
            .style(sized(120.0, 28.0)),
            text_field(
                "second field",
                "Second",
                look(),
                TextFieldEvents {
                    edited: FieldsAction::SecondEdited,
                    finished,
                },
            )
            .style(sized(120.0, 28.0)),
        ))
        .style(Style {
            gap: 20.0,
            ..Style::ROW
        }),
        column(())
            .named("edits")
            .style(sized(10.0, 10.0))
            .describe(Role::Text, edits),
    ))
}

fn make_values(model: &FieldsModel) -> Reactive<String> {
    Reactive::new("edits", edits_words(&model.edits))
}

fn stamp_values(model: &FieldsModel, edits: Reactive<String>) {
    edits.set(edits_words(&model.edits));
}

const fn no_other_events(_: &FieldsModel, _: &host_contract::HostEvent) -> Option<FieldsAction> {
    None
}

type FieldsApp = KitApp<FieldsModel, Reactive<String>, FieldsAction>;

fn started() -> FieldsApp {
    set_time_limit_clock(stopped_clock);
    let mut app = KitApp::new(KitParts {
        model: FieldsModel::default(),
        make_values,
        stamp_values,
        root: two_fields,
        apply,
        other_events: no_other_events,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(400.0, 300.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

fn drained(app: &mut FieldsApp) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
}

fn text_input_requests(requests: &[HostRequest]) -> Vec<&'static str> {
    requests
        .iter()
        .filter_map(|request| match request {
            HostRequest::TextInput(TextInputRequest::Start { .. }) => Some("start"),
            HostRequest::TextInput(TextInputRequest::Stop) => Some("stop"),
            _ => None,
        })
        .collect()
}

fn type_into_focused(app: &mut FieldsApp, text: &str) {
    let document = app
        .text_input()
        .expect("a focused field lends its text input document");
    let caret = document.selection().head;
    document.replace_range(
        InputRange {
            start: caret,
            end: caret,
        },
        text,
    );
    drained(app);
}

fn field_text(app: &FieldsApp, name: &'static str) -> String {
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.id == ControlId::new(name, 0))
        .and_then(|description| description.value.clone())
        .expect("the field is described with its text")
}

fn edits(app: &FieldsApp) -> String {
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.id == ControlId::new("edits", 0))
        .expect("the edits are described")
        .label
        .clone()
}

const fn tab() -> KeyEvent {
    KeyEvent {
        key: Key::Named(NamedKey::Tab),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: None,
    }
}

#[test]
fn the_hosts_text_input_reaches_only_the_focused_field_and_moves_with_the_focus() {
    let mut app = started();
    assert_eq!(text_input_requests(&drained(&mut app)), [""; 0]);
    assert!(app.text_input().is_none());

    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 30.0, 14.0)),
    ));
    app.handle_event(at(
        20,
        HostEventKind::Pointer(mouse(PointerPhase::Up, 30.0, 14.0)),
    ));
    assert_eq!(text_input_requests(&drained(&mut app)), ["start"]);
    type_into_focused(&mut app, "fig");
    assert_eq!(field_text(&app, "first field"), "fig");
    assert_eq!(field_text(&app, "second field"), "");

    app.handle_event(at(30, HostEventKind::Key(tab())));
    assert_eq!(text_input_requests(&drained(&mut app)), ["stop", "start"]);
    type_into_focused(&mut app, "pear");
    assert_eq!(field_text(&app, "first field"), "fig");
    assert_eq!(field_text(&app, "second field"), "pear");
}

#[test]
fn a_change_through_the_document_is_sent_as_the_fields_edit() {
    let mut app = started();
    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 170.0, 14.0)),
    ));
    type_into_focused(&mut app, "pe");
    type_into_focused(&mut app, "ar");
    let caret = app
        .text_input()
        .expect("the second field has the focus")
        .caret_rect(InputOffset(4));
    assert!(
        caret.origin.x > 140.0,
        "the caret {caret:?} lies in the app area, inside the second field"
    );
    app.handle_event(at(
        20,
        HostEventKind::Key(KeyEvent {
            key: Key::Named(NamedKey::Enter),
            ..tab()
        }),
    ));
    assert_eq!(
        edits(&app),
        r#"SecondEdited("pe"), SecondEdited("pear"), Finished"#
    );
}
