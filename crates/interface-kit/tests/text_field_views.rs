use geometry::{Point, Rect, Size};
use host_contract::{
    App, ClipboardContent, ClipboardRepresentation, Composition, EventOutcome, HostEvent,
    HostEventKind, HostRequest, HostState, InputOffset, InputRange, Key, KeyEvent, KeyState,
    ModifierKey, Modifiers, NamedKey, PointerPhase, ServiceResult,
};
use interface_kit::{
    ControlId, ControlState, DescribesControls, FieldEnd, KitApp, KitParts, Role, Style,
    TextFieldEvents, TextFieldLook, TextFieldShape, View, column, row, shown_when, text_field,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::{mouse, text_input_requests};
use crate::view_tree::{at, frame_at, never_kept, sized, state, stopped_clock};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldsAction {
    FirstEdited(String),
    SecondEdited(String),
    LaterEdited(String),
    Finished,
    ShowLater,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldsModel {
    edits: Vec<FieldsAction>,
    later_shown: bool,
}

#[derive(Clone, Copy)]
pub struct FieldsValues {
    edits: Reactive<String>,
    later_shown: Reactive<bool>,
}

fn apply(mut model: FieldsModel, action: FieldsAction) -> FieldsModel {
    if action == FieldsAction::ShowLater {
        model.later_shown = true;
    } else {
        model.edits.push(action);
    }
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

#[derive(Clone, Copy)]
pub struct LaterFieldProps;

fn later_field(_: LaterFieldProps) -> View<FieldsAction> {
    text_field(
        "later field",
        "Later",
        look(),
        TextFieldEvents {
            edited: FieldsAction::LaterEdited,
            finished,
        },
    )
    .style(sized(120.0, 28.0))
}

fn two_fields(values: &FieldsValues) -> View<FieldsAction> {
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
            .describe(Role::Text, values.edits),
        shown_when(values.later_shown, "later", LaterFieldProps, later_field),
    ))
}

fn make_values(model: &FieldsModel) -> FieldsValues {
    FieldsValues {
        edits: Reactive::new("edits", edits_words(&model.edits)),
        later_shown: Reactive::new("later shown", model.later_shown),
    }
}

fn stamp_values(model: &FieldsModel, values: &FieldsValues) {
    values.edits.set(edits_words(&model.edits));
    values.later_shown.set(model.later_shown);
}

fn show_later_on_s(_: &FieldsModel, event: &HostEvent) -> Option<FieldsAction> {
    match &event.kind {
        HostEventKind::Key(key) if key.key == Key::Character("s".to_owned()) => {
            Some(FieldsAction::ShowLater)
        }
        _ => None,
    }
}

pub type FieldsApp = KitApp<FieldsModel, FieldsValues, FieldsAction>;

pub fn started() -> FieldsApp {
    started_on(state(Size::new(400.0, 300.0), 1.0))
}

pub fn started_on(host: HostState) -> FieldsApp {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: FieldsModel::default(),
        make_values,
        stamp_values,
        root: two_fields,
        apply,
        other_events: show_later_on_s,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(host)));
    app.draw_frame(frame_at(0));
    app
}

fn drained(app: &mut FieldsApp) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
}

pub fn type_into_focused(app: &mut FieldsApp, text: &str) {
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

pub fn press(app: &mut FieldsApp, millis: u64, x: f32, y: f32) {
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(mouse(PointerPhase::Down, x, y)),
    ));
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(mouse(PointerPhase::Up, x, y)),
    ));
    drained(app);
}

fn press_key(app: &mut FieldsApp, millis: u64, key: KeyEvent) {
    app.handle_event(at(millis, HostEventKind::Key(key)));
    drained(app);
}

fn focused(app: &FieldsApp) -> Vec<ControlId> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .filter(|description| description.states.contains(ControlState::Focused))
        .map(|description| description.id)
        .collect()
}

fn named_key(named: NamedKey) -> KeyEvent {
    KeyEvent {
        key: Key::Named(named),
        ..tab()
    }
}

const CARET_AFTER_PEAR: Rect = Rect::new(Point::new(176.859_86, 5.0), Size::new(2.0, 18.0));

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
    assert_eq!(caret, CARET_AFTER_PEAR);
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

#[test]
fn a_field_set_up_after_the_app_started_takes_keys() {
    let mut app = started();
    press_key(
        &mut app,
        10,
        KeyEvent {
            key: Key::Character("s".to_owned()),
            ..tab()
        },
    );
    app.draw_frame(frame_at(20));
    press(&mut app, 30, 30.0, 52.0);
    type_into_focused(&mut app, "ab");
    press_key(&mut app, 40, named_key(NamedKey::ArrowLeft));
    let selection = app
        .text_input()
        .expect("the later field has the focus")
        .selection();
    assert_eq!(
        (selection.anchor, selection.head),
        (InputOffset(1), InputOffset(1))
    );
}

#[test]
fn moving_the_focus_ends_the_composition_of_the_field_it_leaves() {
    let mut app = started();
    press(&mut app, 10, 30.0, 14.0);
    app.text_input()
        .expect("the first field has the focus")
        .set_composing(Composition {
            range: InputRange {
                start: InputOffset(0),
                end: InputOffset(0),
            },
            text: "にほ".to_owned(),
            selection_in_text: InputRange {
                start: InputOffset(6),
                end: InputOffset(6),
            },
            clauses: Vec::new(),
        });
    drained(&mut app);
    press_key(&mut app, 20, tab());
    press_key(
        &mut app,
        30,
        KeyEvent {
            modifiers: Modifiers::NONE.with(ModifierKey::Shift),
            ..tab()
        },
    );
    let document = app
        .text_input()
        .expect("the first field has the focus again");
    assert_eq!(document.composing_range(), None);
    assert_eq!(
        document.text_in_range(InputRange {
            start: InputOffset(0),
            end: InputOffset(6),
        }),
        "にほ"
    );
}

#[test]
fn a_write_to_the_document_before_a_key_is_sent_before_the_key() {
    let mut app = started();
    press(&mut app, 10, 30.0, 14.0);
    app.text_input()
        .expect("the first field has the focus")
        .replace_range(
            InputRange {
                start: InputOffset(0),
                end: InputOffset(0),
            },
            "fig",
        );
    app.handle_event(at(20, HostEventKind::Key(named_key(NamedKey::Enter))));
    drained(&mut app);
    assert_eq!(edits(&app), r#"FirstEdited("fig"), Finished"#);
}

#[test]
fn escape_reaches_a_focused_field_which_keeps_the_focus() {
    let mut app = started();
    press(&mut app, 10, 30.0, 14.0);
    press_key(&mut app, 20, named_key(NamedKey::Escape));
    assert_eq!(edits(&app), "Finished");
    assert_eq!(focused(&app), [ControlId::new("first field", 0)]);
}

#[test]
fn tab_passes_over_the_clear_button_of_a_field_that_holds_text() {
    let mut app = started();
    press(&mut app, 10, 30.0, 14.0);
    type_into_focused(&mut app, "fig");
    press_key(&mut app, 20, tab());
    assert_eq!(focused(&app), [ControlId::new("second field", 0)]);
}

#[test]
fn a_press_on_the_platforms_paste_control_pastes_into_the_focused_field() {
    let mut app = started();
    press(&mut app, 10, 200.0, 14.0);

    let outcome = app.handle_event(at(20, HostEventKind::PlatformPasteControlPressed));
    let asked = drained(&mut app)
        .into_iter()
        .find_map(|request| match request {
            HostRequest::Service { id, .. } => Some(id),
            _ => None,
        });
    let result = ServiceResult::ClipboardRead(ClipboardContent {
        representations: vec![ClipboardRepresentation::plain_text("pear")],
    });
    app.handle_event(at(
        30,
        HostEventKind::ServiceReply {
            id: asked.expect("the field asks for the clipboard"),
            result,
        },
    ));
    app.draw_frame(frame_at(40));

    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(field_text(&app, "second field"), "pear");
    assert_eq!(field_text(&app, "first field"), "");
}
