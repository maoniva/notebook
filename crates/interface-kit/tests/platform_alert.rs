use geometry::{Point, Size};
use host_contract::{
    AlertAnswer, AlertButton, AlertButtonKind, AlertField, AlertFieldCheck, Alerts, App,
    Capitalize, EventOutcome, HitKind, HostEvent, HostEventKind, HostRequest, HostState,
    InputChanges, InputContentType, InputOffset, InputRange, Key, KeyEvent, KeyState, Lifecycle,
    Modifiers, NamedKey, PlatformAlert, PointerPhase, RequestId, ReturnKey, ServiceFailure,
    ServiceRequest, ServiceResult, TextCommand, TextInputRequest,
};
use interface_kit::{
    ControlId, DIALOG_VERSIONS, DescribesControls, DialogAnswer, DialogBody, DialogButton,
    DialogButtonKind, DialogContent, DialogEvents, KitApp, KitParts, Role, TextFieldEvents,
    TextFieldLook, TextFieldShape, TextInputUnderOverlay, Version, VersionOnEachPlatform, View,
    column, dialog_checking_wanting, dialog_wanting, leaf, text_field,
};
use reactive_values::{Reactive, Readable, derived, set_time_limit_clock};

use crate::support::{able_ios_host, able_macos_host, draws_nothing, mouse_at};
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};
use crate::views_follower::{ViewsFollower, forget_views_seen, last_views_seen};

const CANCEL: u32 = 7;
const CONFIRM: u32 = 9;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Action {
    Answered(DialogAnswer),
    ClosedFromOutside,
    AskedFromOutside,
    Searched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asks {
    Name,
    Deletion,
    NothingToCancel,
}

#[derive(Debug)]
struct Model {
    asks: Asks,
    open: bool,
    refuses: Option<&'static str>,
    answers: Vec<DialogAnswer>,
}

#[derive(Clone, Copy, Debug)]
struct Values {
    open: Reactive<bool>,
    asks: Reactive<Asks>,
    answers: Reactive<Vec<DialogAnswer>>,
}

fn apply(mut model: Model, action: Action) -> Model {
    match action {
        Action::Answered(answer) => {
            model.open = answer.text.is_some() && answer.text.as_deref() == model.refuses;
            model.answers.push(answer);
        }
        Action::ClosedFromOutside => model.open = false,
        Action::AskedFromOutside => model.open = true,
        Action::Searched => {}
    }
    model
}

fn button(key: u32, label: &str, kind: DialogButtonKind) -> DialogButton {
    DialogButton {
        key,
        label: label.to_owned(),
        kind,
    }
}

fn content(asks: Asks) -> DialogContent {
    let cancel = button(CANCEL, "Cancel", DialogButtonKind::Cancel);
    let (title, message, body, confirm) = match asks {
        Asks::Name => (
            "Rename Fruit",
            None,
            DialogBody::TextField {
                text: "Apples".to_owned(),
                placeholder: "Name".to_owned(),
                label: "Name of the Fruit".to_owned(),
            },
            button(CONFIRM, "Rename", DialogButtonKind::Default),
        ),
        Asks::Deletion => (
            "Throw Away Apples?",
            Some("It cannot be brought back.".to_owned()),
            DialogBody::Nothing,
            button(CONFIRM, "Throw Away", DialogButtonKind::Destructive),
        ),
        Asks::NothingToCancel => (
            "Out of Apples",
            None,
            DialogBody::Nothing,
            button(CONFIRM, "OK", DialogButtonKind::Default),
        ),
    };
    DialogContent {
        id: ControlId::new("fruit dialog", 0),
        title: title.to_owned(),
        message,
        body,
        buttons: match asks {
            Asks::NothingToCancel => vec![confirm],
            _ => vec![cancel, confirm],
        },
    }
}

fn problem(taken: &String, typed: &str) -> Option<String> {
    if typed.is_empty() {
        Some("A fruit needs a name.".to_owned())
    } else if typed == taken {
        Some(format!("There is already a fruit named {taken}."))
    } else {
        None
    }
}

fn fruit_dialog(asks: Reactive<Asks>) -> View<Action> {
    fruit_dialog_wanting(DIALOG_VERSIONS, asks)
}

const OURS_ON_IOS: VersionOnEachPlatform = VersionOnEachPlatform {
    ios: Version::Drawn,
    ..DIALOG_VERSIONS
};

fn our_fruit_dialog_on_ios(asks: Reactive<Asks>) -> View<Action> {
    fruit_dialog_wanting(OURS_ON_IOS, asks)
}

fn our_unchecked_fruit_dialog_on_ios(asks: Reactive<Asks>) -> View<Action> {
    dialog_wanting(
        OURS_ON_IOS,
        derived("fruit dialog content", move || content(asks.get())),
        DialogEvents {
            answered: Action::Answered,
        },
    )
}

fn fruit_dialog_wanting(wanted: VersionOnEachPlatform, asks: Reactive<Asks>) -> View<Action> {
    dialog_checking_wanting(
        wanted,
        derived("fruit dialog content", move || content(asks.get())),
        "Pears".to_owned(),
        problem,
        DialogEvents {
            answered: Action::Answered,
        },
    )
}

fn root(values: &Values) -> View<Action> {
    column(())
        .named("root")
        .overlay(values.open, "fruit dialog", values.asks, fruit_dialog)
}

fn root_over_a_views_follower(values: &Values) -> View<Action> {
    column((leaf("views follower", ViewsFollower),))
        .named("root")
        .overlay(values.open, "fruit dialog", values.asks, fruit_dialog)
}

fn root_wanting_ours_on_ios(values: &Values) -> View<Action> {
    column((leaf("views follower", ViewsFollower),))
        .named("root")
        .overlay(
            values.open,
            "fruit dialog",
            values.asks,
            our_fruit_dialog_on_ios,
        )
}

fn root_wanting_ours_unchecked_on_ios(values: &Values) -> View<Action> {
    column(()).named("root").overlay(
        values.open,
        "fruit dialog",
        values.asks,
        our_unchecked_fruit_dialog_on_ios,
    )
}

fn closed_from_outside(_: &Model, event: &HostEvent) -> Option<Action> {
    matches!(event.kind, HostEventKind::WindowFocus(false)).then_some(Action::ClosedFromOutside)
}

fn root_with_a_search_field(values: &Values) -> View<Action> {
    column((text_field(
        "search field",
        "Search",
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: "Search".to_owned(),
        },
        TextFieldEvents {
            edited: |_| Action::Searched,
            finished: |_| Action::Searched,
        },
    ),))
    .named("root")
    .overlay(values.open, "fruit dialog", values.asks, fruit_dialog)
}

const SEARCH_FIELD_STARTS: HostRequest = HostRequest::TextInput(TextInputRequest::Start {
    content_type: InputContentType {
        multiline: false,
        autocorrect: false,
        spellcheck: false,
        capitalize: Capitalize::None,
        return_key: ReturnKey::Done,
    },
    scroller: None,
});

const ASKED_FROM_OUTSIDE: HostEventKind = HostEventKind::Lifecycle(Lifecycle::Foreground);
const CLOSED_FROM_OUTSIDE: HostEventKind = HostEventKind::Lifecycle(Lifecycle::Background);

fn asked_or_closed_from_outside(_: &Model, event: &HostEvent) -> Option<Action> {
    if event.kind == ASKED_FROM_OUTSIDE {
        Some(Action::AskedFromOutside)
    } else if event.kind == CLOSED_FROM_OUTSIDE {
        Some(Action::ClosedFromOutside)
    } else {
        None
    }
}

type FruitApp = KitApp<Model, Values, Action>;

fn showing_alerts() -> HostState {
    let mut state = state(Size::new(500.0, 300.0), 1.0);
    state.abilities.alerts = Alerts::Platform;
    state
}

fn asking_and_refusing(asks: Asks, refuses: Option<&'static str>) -> FruitApp {
    let model = Model {
        asks,
        open: true,
        refuses,
        answers: Vec::new(),
    };
    started(model, root, closed_from_outside)
}

fn started(
    model: Model,
    root: fn(&Values) -> View<Action>,
    other_events: fn(&Model, &HostEvent) -> Option<Action>,
) -> FruitApp {
    started_on(showing_alerts(), model, root, other_events)
}

fn asking_on(mut state: HostState, asks: Asks, root: fn(&Values) -> View<Action>) -> FruitApp {
    state.area.size = Size::new(500.0, 300.0);
    state.abilities.alerts = Alerts::Platform;
    let model = Model {
        asks,
        open: true,
        refuses: None,
        answers: Vec::new(),
    };
    started_on(state, model, root, closed_from_outside)
}

fn started_on(
    state: HostState,
    model: Model,
    root: fn(&Values) -> View<Action>,
    other_events: fn(&Model, &HostEvent) -> Option<Action>,
) -> FruitApp {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model,
        make_values: |model: &Model| Values {
            open: Reactive::new("fruit dialog open", model.open),
            asks: Reactive::new("fruit dialog asks", model.asks),
            answers: Reactive::new("fruit dialog answers", Vec::new()),
        },
        stamp_values: |model: &Model, values: &Values| {
            values.open.set(model.open);
            values.answers.set(model.answers.clone());
        },
        root,
        apply,
        other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(state)));
    app.draw_frame(frame_at(0));
    app
}

fn asking(asks: Asks) -> FruitApp {
    asking_and_refusing(asks, None)
}

fn alert_requests(app: &mut FruitApp) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests.retain(|request| {
        matches!(
            request,
            HostRequest::Service { .. }
                | HostRequest::CloseAlert(_)
                | HostRequest::AlertFieldChecked(..)
                | HostRequest::TextInput(_)
        )
    });
    requests
}

fn alert_asked_for(app: &mut FruitApp) -> (RequestId, PlatformAlert) {
    let mut requests = alert_requests(app);
    assert_eq!(requests.len(), 1, "one alert is asked for: {requests:?}");
    match requests.pop() {
        Some(HostRequest::Service {
            id,
            service: ServiceRequest::ShowAlert(alert),
        }) => (id, *alert),
        other => panic!("an alert is asked for, not {other:?}"),
    }
}

fn reply(app: &mut FruitApp, id: RequestId, result: ServiceResult) {
    app.handle_event(at(100, HostEventKind::ServiceReply { id, result }));
}

fn answer(app: &mut FruitApp, id: RequestId, button: Option<usize>, text: Option<&str>) {
    let text = text.map(str::to_owned);
    reply(
        app,
        id,
        ServiceResult::AlertAnswered(AlertAnswer { button, text }),
    );
}

fn answered(button: u32, text: Option<&str>) -> DialogAnswer {
    DialogAnswer {
        button,
        text: text.map(str::to_owned),
    }
}

fn change_text(app: &mut FruitApp, alert: RequestId, text: &str) -> Vec<HostRequest> {
    let text = text.to_owned();
    app.handle_event(at(50, HostEventKind::AlertTextChanged { alert, text }));
    alert_requests(app)
}

fn answers(app: &FruitApp) -> Vec<DialogAnswer> {
    app.values().answers.get()
}

fn shows_a_dialog(app: &FruitApp) -> bool {
    (app.control_descriptions().as_slice().iter()).any(|control| control.role == Role::Dialog)
}

fn press_escape(app: &mut FruitApp, millis: u64) -> EventOutcome {
    let escape = KeyEvent {
        key: Key::Named(NamedKey::Escape),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: None,
    };
    app.handle_event(at(millis, HostEventKind::Key(escape)))
}

fn refused(problem: &str) -> AlertFieldCheck {
    AlertFieldCheck::Refused {
        problem: Some(problem.to_owned()),
    }
}

fn alert_button(label: &str, kind: AlertButtonKind) -> AlertButton {
    AlertButton {
        label: label.to_owned(),
        kind,
    }
}

#[test]
fn a_dialog_is_handed_to_a_host_that_shows_alerts_as_the_app_describes_it_and_only_once() {
    let mut app = asking(Asks::Deletion);

    assert_eq!(
        alert_asked_for(&mut app).1,
        PlatformAlert {
            title: "Throw Away Apples?".to_owned(),
            message: Some("It cannot be brought back.".to_owned()),
            field: None,
            buttons: vec![
                alert_button("Cancel", AlertButtonKind::Cancel),
                alert_button("Throw Away", AlertButtonKind::Destructive),
            ],
        }
    );
    app.handle_event(at(50, HostEventKind::Wake));
    app.draw_frame(frame_at(50));
    assert_eq!(alert_requests(&mut app), []);
}

#[test]
fn a_dialog_that_asks_for_a_name_is_handed_over_with_its_field_and_asks_for_no_text_input() {
    let mut app = asking(Asks::Name);
    let (_, alert) = alert_asked_for(&mut app);

    assert_eq!(
        alert.field,
        Some(AlertField {
            text: "Apples".to_owned(),
            placeholder: "Name".to_owned(),
            label: "Name of the Fruit".to_owned(),
            check: AlertFieldCheck::Accepted,
        })
    );
    assert!(app.text_input().is_none());
}

#[test]
fn a_dialog_the_platform_shows_is_not_drawn_or_described_and_lets_nothing_past() {
    let mut app = asking(Asks::Name);
    let (id, _) = alert_asked_for(&mut app);

    assert!(draws_nothing(&app.draw_frame(frame_at(50)).display_list));
    assert!(!shows_a_dialog(&app));
    assert_eq!(app.hit_kind(Point::new(250.0, 150.0)), HitKind::Control);
    assert_eq!(
        mouse_at(&mut app, 60, PointerPhase::Down, 250.0, 150.0),
        EventOutcome::Handled
    );
    assert_eq!(press_escape(&mut app, 70), EventOutcome::Handled);
    assert_eq!(alert_requests(&mut app), []);

    answer(&mut app, id, Some(0), Some("Apples"));
    assert_eq!(press_escape(&mut app, 110), EventOutcome::Ignored);
}

#[test]
fn the_reply_answers_the_key_of_the_button_pressed_with_the_text_of_the_field() {
    let mut app = asking(Asks::Name);
    let (id, _) = alert_asked_for(&mut app);

    answer(&mut app, id, Some(1), Some("Plums"));

    assert_eq!(answers(&app), [answered(CONFIRM, Some("Plums"))]);
    app.draw_frame(frame_at(100));
    assert_eq!(alert_requests(&mut app), []);
}

#[test]
fn an_alert_closed_with_no_button_pressed_or_never_shown_answers_cancel() {
    for result in [
        ServiceResult::AlertAnswered(AlertAnswer::default()),
        ServiceResult::Failed(ServiceFailure::Unavailable),
    ] {
        let mut app = asking(Asks::Deletion);
        let (id, _) = alert_asked_for(&mut app);

        reply(&mut app, id, result);

        assert_eq!(answers(&app), [answered(CANCEL, None)]);
        assert_eq!(alert_requests(&mut app), []);
    }
}

#[test]
fn each_text_typed_into_the_alert_is_checked_and_its_problem_shows_from_the_first_change_on() {
    let mut app = asking(Asks::Name);
    let (id, _) = alert_asked_for(&mut app);
    let checked = |check| [HostRequest::AlertFieldChecked(id, check)];

    assert_eq!(
        change_text(&mut app, id, ""),
        checked(refused("A fruit needs a name."))
    );
    assert_eq!(
        change_text(&mut app, id, "Pears"),
        checked(refused("There is already a fruit named Pears."))
    );
    assert_eq!(
        change_text(&mut app, id, "Pearson"),
        checked(AlertFieldCheck::Accepted)
    );
}

#[test]
fn a_refused_button_answers_nothing_and_the_alert_is_asked_for_again_with_its_text_and_problem() {
    let mut app = asking(Asks::Name);
    let (id, _) = alert_asked_for(&mut app);

    answer(&mut app, id, Some(1), Some("Pears"));

    assert_eq!(answers(&app), []);
    let (again, alert) = alert_asked_for(&mut app);
    assert_ne!(again, id);
    let field = alert.field.expect("the alert has a field");
    assert_eq!(field.text, "Pears");
    assert_eq!(
        field.check,
        refused("There is already a fruit named Pears.")
    );
}

#[test]
fn an_answer_whose_opener_keeps_the_dialog_open_asks_for_the_alert_again_with_its_text() {
    let mut app = asking_and_refusing(Asks::Name, Some("Plums"));
    let (id, _) = alert_asked_for(&mut app);

    answer(&mut app, id, Some(1), Some("Plums"));

    assert_eq!(answers(&app), [answered(CONFIRM, Some("Plums"))]);
    let (again, alert) = alert_asked_for(&mut app);
    assert_eq!(alert.field.expect("the alert has a field").text, "Plums");
    answer(&mut app, again, Some(0), Some("Plums"));
    assert_eq!(alert_requests(&mut app), []);
}

#[test]
fn an_alert_whose_opener_closes_it_is_closed_by_the_host_and_its_late_reply_answers_nothing() {
    let mut app = asking(Asks::Deletion);
    let (id, _) = alert_asked_for(&mut app);

    app.handle_event(at(50, HostEventKind::WindowFocus(false)));
    app.draw_frame(frame_at(50));

    assert_eq!(alert_requests(&mut app), [HostRequest::CloseAlert(id)]);
    answer(&mut app, id, Some(1), None);
    assert_eq!(answers(&app), []);
}

#[test]
fn a_dialog_with_no_cancel_button_is_the_kits_on_a_host_that_shows_alerts_too() {
    let mut app = asking(Asks::NothingToCancel);

    assert_eq!(alert_requests(&mut app), []);
    assert!(shows_a_dialog(&app));
}

#[test]
fn an_alert_takes_text_input_from_the_field_under_it_and_is_closed_before_the_field_has_it_again() {
    let model = Model {
        asks: Asks::Deletion,
        open: false,
        refuses: None,
        answers: Vec::new(),
    };
    let mut app = started(
        model,
        root_with_a_search_field,
        asked_or_closed_from_outside,
    );
    mouse_at(&mut app, 10, PointerPhase::Down, 20.0, 10.0);
    mouse_at(&mut app, 11, PointerPhase::Up, 20.0, 10.0);
    app.draw_frame(frame_at(12));
    assert_eq!(
        alert_requests(&mut app),
        [
            SEARCH_FIELD_STARTS,
            HostRequest::TextInput(TextInputRequest::RaiseKeyboard),
            HostRequest::TextInput(TextInputRequest::Changed(InputChanges {
                text: false,
                selection: true,
                geometry: true,
            })),
        ]
    );

    app.handle_event(at(20, ASKED_FROM_OUTSIDE));
    app.draw_frame(frame_at(21));
    let asked = alert_requests(&mut app);
    let [
        HostRequest::TextInput(TextInputRequest::Stop),
        HostRequest::Service { id: alert, service },
    ] = asked.as_slice()
    else {
        panic!("text input stops and an alert is asked for, not {asked:?}");
    };
    assert_eq!(
        *service,
        ServiceRequest::ShowAlert(Box::new(PlatformAlert {
            title: "Throw Away Apples?".to_owned(),
            message: Some("It cannot be brought back.".to_owned()),
            field: None,
            buttons: vec![
                alert_button("Cancel", AlertButtonKind::Cancel),
                alert_button("Throw Away", AlertButtonKind::Destructive),
            ],
        }))
    );

    app.handle_event(at(30, CLOSED_FROM_OUTSIDE));
    app.draw_frame(frame_at(31));

    assert_eq!(
        alert_requests(&mut app),
        [
            HostRequest::CloseAlert(*alert),
            SEARCH_FIELD_STARTS,
            HostRequest::TextInput(TextInputRequest::RaiseKeyboard)
        ]
    );
}

const fn input_range(end: usize) -> InputRange {
    InputRange {
        start: InputOffset(0),
        end: InputOffset(end),
    }
}

#[test]
fn a_dialog_wanted_as_ours_on_ios_is_drawn_there_and_its_field_takes_the_typing() {
    let mut app = asking_on(able_ios_host(), Asks::Name, root_wanting_ours_on_ios);

    assert!(shows_a_dialog(&app));
    let requests = alert_requests(&mut app);
    assert!(
        matches!(
            requests.as_slice(),
            [
                HostRequest::TextInput(TextInputRequest::Start { .. }),
                HostRequest::TextInput(TextInputRequest::RaiseKeyboard),
                ..
            ]
        ),
        "text input starts and no alert is asked for: {requests:?}"
    );
    app.text_input()
        .expect("the dialog's field holds text input")
        .replace_range(input_range(6), "Plums");
    assert_eq!(
        app.text_input()
            .expect("the dialog's field holds text input")
            .text_in_range(input_range(5)),
        "Plums"
    );
}

#[test]
fn a_dialog_wanted_as_ours_on_ios_is_the_platforms_on_the_mac() {
    let mut app = asking_on(able_macos_host(), Asks::Name, root_wanting_ours_on_ios);

    assert_eq!(alert_asked_for(&mut app).1.title, "Rename Fruit");
    assert!(!shows_a_dialog(&app));
}

#[test]
fn a_dialog_that_checks_nothing_may_be_wanted_as_ours_too() {
    let mut app = asking_on(
        able_ios_host(),
        Asks::Deletion,
        root_wanting_ours_unchecked_on_ios,
    );

    assert!(shows_a_dialog(&app));
    assert_eq!(alert_requests(&mut app), []);
}

#[test]
fn a_leaf_that_follows_the_views_is_told_what_becomes_of_the_text_input_under_either_dialog() {
    let under = |asks, root| {
        forget_views_seen();
        let mut app = asking_on(able_ios_host(), asks, root);
        let while_open = last_views_seen().text_input_under_overlay;
        app.handle_event(at(50, HostEventKind::WindowFocus(false)));
        app.draw_frame(frame_at(50));
        (while_open, last_views_seen().text_input_under_overlay)
    };

    assert_eq!(
        under(Asks::Name, root_over_a_views_follower),
        (TextInputUnderOverlay::Stopped, TextInputUnderOverlay::Left)
    );
    assert_eq!(
        under(Asks::Name, root_wanting_ours_on_ios),
        (
            TextInputUnderOverlay::HeldByItsField,
            TextInputUnderOverlay::Left
        )
    );
    assert_eq!(
        under(Asks::Deletion, root_wanting_ours_on_ios),
        (TextInputUnderOverlay::Left, TextInputUnderOverlay::Left)
    );
}

#[test]
fn an_alert_keeps_text_commands_the_edit_menu_and_the_paste_control_until_it_closed() {
    let mut app = asking(Asks::Name);
    let (id, _) = alert_asked_for(&mut app);
    let outcomes = |app: &mut FruitApp, millis| {
        [
            HostEventKind::TextCommand(TextCommand::SelectAll),
            HostEventKind::EditMenuWanted {
                after_tap_in_place: false,
            },
            HostEventKind::PlatformPasteControlPressed,
        ]
        .map(|kind| app.handle_event(at(millis, kind)))
    };

    assert_eq!(outcomes(&mut app, 50), [EventOutcome::Handled; 3]);
    answer(&mut app, id, Some(0), None);
    assert_eq!(outcomes(&mut app, 110), [EventOutcome::Ignored; 3]);
}
