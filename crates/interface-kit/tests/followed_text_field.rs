use geometry::Size;
use host_contract::{
    App, HostEvent, HostEventKind, HostRequest, InputChanges, InputRange, Key, KeyEvent, KeyState,
    Modifiers, NamedKey, PointerPhase, TextInputRequest,
};
use interface_kit::{
    ControlId, DescribesControls, FieldEnd, KitApp, KitParts, TextFieldEvents, TextFieldLook,
    TextFieldShape, View, column, text_field_following,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::mouse;
use crate::view_tree::{at, frame_at, never_kept, sized, state, stopped_clock};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Action {
    Edited(String),
    Finished(FieldEnd),
}

#[derive(Debug)]
struct Model {
    text: String,
}

#[derive(Clone, Copy)]
struct Values {
    text: Reactive<String>,
}

fn apply(_: Model, action: Action) -> Model {
    match action {
        Action::Edited(text) => Model { text },
        Action::Finished(_) => Model {
            text: String::new(),
        },
    }
}

fn root(values: &Values) -> View<Action> {
    column((text_field_following(
        "field",
        "Field",
        TextFieldLook {
            shape: TextFieldShape::Capsule,
            leading: None,
            placeholder: "Search".to_owned(),
        },
        TextFieldEvents {
            edited: Action::Edited,
            finished: Action::Finished,
        },
        values.text,
    )
    .style(sized(200.0, 28.0)),))
}

fn make_values(model: &Model) -> Values {
    Values {
        text: Reactive::new("text", model.text.clone()),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.text.set(model.text.clone());
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<Action> {
    None
}

type FollowedApp = KitApp<Model, Values, Action>;

fn started(text: &str) -> FollowedApp {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            text: text.to_owned(),
        },
        make_values,
        stamp_values,
        root,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(400.0, 300.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

fn drained(app: &mut FollowedApp) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
}

fn text_input_requests(requests: &[HostRequest]) -> Vec<TextInputRequest> {
    requests
        .iter()
        .filter_map(|request| match request {
            HostRequest::TextInput(text_input) => Some(*text_input),
            _ => None,
        })
        .collect()
}

fn field_text(app: &FollowedApp) -> Option<String> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.id == ControlId::new("field", 0))
        .and_then(|description| description.value.clone())
}

fn pressed_on_the_field(app: &mut FollowedApp) -> Vec<HostRequest> {
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        app.handle_event(at(10, HostEventKind::Pointer(mouse(phase, 100.0, 14.0))));
    }
    drained(app)
}

#[test]
fn a_field_following_a_value_shows_it_and_raises_the_keyboard_as_it_takes_the_focus() {
    let mut app = started("plan");

    let requests = pressed_on_the_field(&mut app);

    assert_eq!(field_text(&app).as_deref(), Some("plan"));
    assert_eq!(
        text_input_requests(&requests)
            .iter()
            .filter_map(|request| match request {
                TextInputRequest::Start { .. } => Some("start"),
                TextInputRequest::RaiseKeyboard => Some("raise keyboard"),
                _ => None,
            })
            .collect::<Vec<_>>(),
        ["start", "raise keyboard"]
    );
}

#[test]
fn a_field_following_a_value_takes_a_change_made_by_an_action_and_tells_the_host() {
    let mut app = started("");
    pressed_on_the_field(&mut app);
    let document = app.text_input().expect("the field lends its document");
    document.replace_range(InputRange::default(), "ab");
    drained(&mut app);

    app.handle_event(at(
        20,
        HostEventKind::Key(KeyEvent {
            key: Key::Named(NamedKey::Escape),
            state: KeyState::Pressed,
            modifiers: Modifiers::NONE,
            text: None,
            repeat: false,
        }),
    ));
    app.draw_frame(frame_at(30));
    let requests = drained(&mut app);

    assert_eq!(field_text(&app).as_deref(), Some(""));
    assert_eq!(
        text_input_requests(&requests),
        [TextInputRequest::Changed(InputChanges {
            text: true,
            selection: true,
            geometry: true,
        })]
    );
}
