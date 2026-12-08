use std::cell::Cell;

use drawing::DisplayList;
use geometry::{Point, Size};
use host_contract::{
    App, EventOutcome, Haptics, HitKind, HostEvent, HostEventKind, HostRequest, HostTime, Key,
    KeyEvent, NamedKey, PointerPhase, TextInputRequest,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, KitApp,
    KitParts, Role, TextFieldEvents, TextFieldLook, TextFieldShape, View, ViewsSeen,
    WrappedControl, button, column, shown_when, text_field, wrapped,
};
use reactive_values::Reactive;

use crate::support::mouse;
use crate::view_tree::logged_app::{
    BUTTON, Log, Logged, Values, focused, letter, log_view, logged, press_control_tab, press_key,
    started, tab,
};
use crate::view_tree::{at, frame_at, never_kept, rect, sized, state};

fn typed(key: &KeyEvent) -> Option<Logged> {
    matches!(key.key, Key::Character(_)).then_some(Logged::Key("typed"))
}

#[derive(Clone, Copy)]
struct NoProps;

fn text_area(_: NoProps) -> View<Logged> {
    column(())
        .named("text area")
        .style(sized(200.0, 100.0))
        .describe(Role::TextArea, "Notes")
        .on_key(typed)
        .focused_at_start()
}

fn press_button(_: NoProps) -> View<Logged> {
    button("Press")
        .named("button")
        .style(BUTTON)
        .describe(Role::Button, "Press")
        .on_press(Logged::Pressed("button"))
}

const fn log_is_empty(log: &Log) -> bool {
    log.is_empty()
}

fn text_area_disabled_while_one_thing_is_logged(log: &Log) -> ControlDescriptions {
    let mut descriptions = ControlDescriptions::default();
    descriptions.push(ControlDescription {
        id: ControlId::new("text area", 0),
        parent: None,
        role: Role::TextArea,
        label: "Notes".to_owned(),
        value: None,
        rect: rect(0.0, 20.0, 200.0, 100.0),
        states: ControlStates::NONE.with_if(ControlState::Disabled, log.len() == 1),
        place_in_set: None,
        problem: None,
    });
    descriptions
}

fn typed_described(_: &ControlDescription, key: &KeyEvent) -> Option<Logged> {
    typed(key)
}

const fn log_has_something(log: &Log) -> bool {
    !log.is_empty()
}

fn text_area_once_something_is_logged(values: &Values) -> View<Logged> {
    shown_when(
        values.log.map(log_has_something),
        "late text area",
        NoProps,
        text_area,
    )
}

fn text_area_described_late_after(first: View<Logged>, values: &Values) -> View<Logged> {
    column((
        first,
        text_area_once_something_is_logged(values),
        log_view(values),
    ))
    .named("root")
}

fn text_area_described_late(values: &Values) -> View<Logged> {
    text_area_described_late_after(press_button(NoProps), values)
}

fn search_field() -> View<Logged> {
    text_field(
        "search field",
        "Search",
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: "Search".to_owned(),
        },
        TextFieldEvents {
            edited: |_| Logged::Field("edited"),
            finished: |_| Logged::Field("finished"),
        },
    )
    .style(sized(120.0, 28.0))
}

fn text_area_described_late_after_a_search_field(values: &Values) -> View<Logged> {
    text_area_described_late_after(search_field(), values)
}

fn search_field_focused_at_start(_: NoProps) -> View<Logged> {
    search_field().focused_at_start()
}

fn search_field_described_late(values: &Values) -> View<Logged> {
    column((
        shown_when(
            values.log.map(log_has_something),
            "late search field",
            NoProps,
            search_field_focused_at_start,
        ),
        log_view(values),
    ))
    .named("root")
}

thread_local! {
    static FOCUS_TOLD: Cell<Option<ControlId>> = const { Cell::new(None) };
}

struct FocusFollower {
    keeps_focus_on: Option<ControlId>,
}

impl WrappedControl for FocusFollower {
    fn handle_event(&mut self, _: &HostEvent) -> Option<EventOutcome> {
        None
    }

    fn draw(&mut self, _: &mut DisplayList) {}

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}

    fn follow_views(&mut self, views: &ViewsSeen) {
        FOCUS_TOLD.set(Some(views.focus.focused));
        if let (Some(_), Some(control)) = (self.keeps_focus_on, views.focused_by_views) {
            self.keeps_focus_on = Some(control);
        }
    }

    fn keyboard_focus(&self) -> Option<ControlId> {
        self.keeps_focus_on
    }
}

fn text_area_described_late_beside_a_focus_follower(values: &Values) -> View<Logged> {
    text_area_described_late_after(
        wrapped(
            "focus follower",
            FocusFollower {
                keeps_focus_on: Some(ControlId::new("root", 0)),
            },
        )
        .style(sized(10.0, 10.0)),
        values,
    )
}

fn vanishing_button(values: &Values) -> View<Logged> {
    shown_when(
        values.log.map(log_is_empty),
        "vanishing button",
        NoProps,
        press_button,
    )
}

fn text_area_focused_at_start(values: &Values) -> View<Logged> {
    column((
        vanishing_button(values),
        text_area(NoProps),
        log_view(values),
    ))
    .named("root")
}

fn text_area_disabled_for_a_while(values: &Values) -> View<Logged> {
    column((
        vanishing_button(values),
        column(())
            .named("text area")
            .style(sized(200.0, 100.0))
            .describe_from(values.log.map(text_area_disabled_while_one_thing_is_logged))
            .on_described_key(typed_described)
            .focused_at_start(),
        log_view(values),
    ))
    .named("root")
}

fn nothing_focused_at_start(values: &Values) -> View<Logged> {
    column((
        press_button(NoProps),
        column(())
            .named("text area")
            .style(sized(200.0, 100.0))
            .describe(Role::TextArea, "Notes")
            .on_key(typed),
        log_view(values),
    ))
    .named("root")
}

#[test]
fn escape_on_a_button_gives_the_focus_back_to_the_text_area_focused_at_start() {
    let mut app = started(text_area_focused_at_start, Haptics::NotPlayed);
    press_control_tab(&mut app, 10);
    let on_button = focused(&app);

    press_key(&mut app, 20, Key::Named(NamedKey::Escape));
    let after_escape = focused(&app);
    press_key(&mut app, 30, letter("x"));

    assert_eq!(on_button, [ControlId::new("button", 0)]);
    assert_eq!(after_escape, [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "Key(\"typed\")");
}

#[test]
fn a_focused_button_that_vanishes_gives_the_focus_to_the_text_area_focused_at_start() {
    let mut app = started(text_area_focused_at_start, Haptics::NotPlayed);
    press_control_tab(&mut app, 10);
    press_key(&mut app, 20, Key::Named(NamedKey::Enter));

    press_key(&mut app, 30, letter("x"));

    assert_eq!(focused(&app), [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "Pressed(\"button\"), Key(\"typed\")");
}

#[test]
fn a_focused_button_that_vanishes_while_the_control_focused_at_start_is_disabled_gives_the_focus_to_the_main_control()
 {
    let mut app = started(text_area_disabled_for_a_while, Haptics::NotPlayed);
    press_control_tab(&mut app, 10);
    press_key(&mut app, 20, Key::Named(NamedKey::Enter));

    press_key(&mut app, 30, letter("x"));

    assert_eq!(focused(&app), []);
    assert_eq!(logged(&app), "Pressed(\"button\")");
}

#[test]
fn escape_on_the_main_control_gives_the_focus_back_to_the_control_focused_at_start_once_it_is_enabled()
 {
    let mut app = started(text_area_disabled_for_a_while, Haptics::NotPlayed);
    press_control_tab(&mut app, 10);
    press_key(&mut app, 20, Key::Named(NamedKey::Enter));
    press_key(&mut app, 30, letter("n"));
    let on_main_control = focused(&app);

    press_key(&mut app, 40, Key::Named(NamedKey::Escape));
    let after_escape = focused(&app);
    press_key(&mut app, 50, letter("x"));

    assert_eq!(on_main_control, []);
    assert_eq!(after_escape, [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "Pressed(\"button\"), App, Key(\"typed\")");
}

#[test]
fn escape_on_a_button_gives_the_focus_back_to_the_main_control_when_no_view_is_focused_at_start() {
    let mut app = started(nothing_focused_at_start, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());
    let on_button = focused(&app);

    press_key(&mut app, 20, Key::Named(NamedKey::Escape));
    press_key(&mut app, 30, letter("x"));

    assert_eq!(on_button, [ControlId::new("button", 0)]);
    assert_eq!(focused(&app), []);
    assert_eq!(logged(&app), "nothing");
}

#[test]
fn the_focus_starts_on_a_control_focused_at_start_once_an_event_describes_it() {
    let mut app = started(text_area_described_late, Haptics::NotPlayed);
    let at_start = focused(&app);

    press_key(&mut app, 10, letter("n"));
    let after_described = focused(&app);
    press_key(&mut app, 20, letter("x"));

    assert_eq!(at_start, []);
    assert_eq!(after_described, [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "App, Key(\"typed\")");
}

#[test]
fn a_control_focused_at_start_described_after_a_key_moved_the_focus_leaves_the_focus_there_until_escape()
 {
    let mut app = started(text_area_described_late, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());

    press_key(&mut app, 20, Key::Named(NamedKey::Enter));
    let after_described = focused(&app);
    press_key(&mut app, 30, Key::Named(NamedKey::Escape));

    assert_eq!(after_described, [ControlId::new("button", 0)]);
    assert_eq!(focused(&app), [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "Pressed(\"button\")");
}

#[test]
fn a_control_focused_at_start_described_after_a_press_moved_the_focus_leaves_the_focus_there() {
    let mut app = started(
        text_area_described_late_after_a_search_field,
        Haptics::NotPlayed,
    );
    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 10.0, 10.0)),
    ));
    app.handle_event(at(
        20,
        HostEventKind::Pointer(mouse(PointerPhase::Up, 10.0, 10.0)),
    ));

    press_key(&mut app, 30, Key::Named(NamedKey::Enter));

    assert_eq!(focused(&app), [ControlId::new("search field", 0)]);
    assert_eq!(logged(&app), "Field(\"finished\")");
}

#[test]
fn escape_gives_the_focus_back_to_a_control_focused_at_start_that_an_event_described_late() {
    let mut app = started(text_area_described_late, Haptics::NotPlayed);
    press_key(&mut app, 10, letter("n"));
    press_control_tab(&mut app, 20);
    let on_button = focused(&app);

    press_key(&mut app, 30, Key::Named(NamedKey::Escape));
    let after_escape = focused(&app);
    press_key(&mut app, 40, letter("x"));

    assert_eq!(on_button, [ControlId::new("button", 0)]);
    assert_eq!(after_escape, [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "App, Key(\"typed\")");
}

#[test]
fn a_wrapped_control_that_keeps_the_focus_is_told_of_a_late_start_and_keeps_it_there() {
    let mut app = started(
        text_area_described_late_beside_a_focus_follower,
        Haptics::NotPlayed,
    );

    press_key(&mut app, 10, letter("n"));
    app.draw_frame(frame_at(20));
    press_key(&mut app, 30, letter("x"));

    assert_eq!(focused(&app), [ControlId::new("text area", 0)]);
    assert_eq!(logged(&app), "App, Key(\"typed\")");
}

#[test]
fn the_host_s_text_input_starts_for_a_text_field_focused_at_start_that_an_event_described_late() {
    let mut app = started(search_field_described_late, Haptics::NotPlayed);
    let mut at_start = Vec::new();
    app.drain_requests(&mut at_start);

    press_key(&mut app, 10, letter("n"));
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    assert!(
        !at_start
            .iter()
            .any(|request| matches!(request, HostRequest::TextInput(_)))
    );
    assert_eq!(focused(&app), [ControlId::new("search field", 0)]);
    assert!(requests.iter().any(|request| matches!(
        request,
        HostRequest::TextInput(TextInputRequest::Start { .. })
    )));
}

#[derive(Debug, Default)]
struct TextAreaShownByWarmUp {
    text_area_shown: Cell<bool>,
}

fn text_area_shown_value(model: &TextAreaShownByWarmUp) -> Reactive<bool> {
    Reactive::new("text area shown", model.text_area_shown.get())
}

fn stamp_text_area_shown(model: &TextAreaShownByWarmUp, shown: &Reactive<bool>) {
    shown.set(model.text_area_shown.get());
}

fn text_area_shown_by_the_warm_up(shown: &Reactive<bool>) -> View<Logged> {
    column((
        wrapped(
            "focus watcher",
            FocusFollower {
                keeps_focus_on: None,
            },
        )
        .style(sized(10.0, 10.0)),
        shown_when(*shown, "warmed text area", NoProps, text_area),
    ))
    .named("root")
}

const fn no_other_events(_: &TextAreaShownByWarmUp, _: &HostEvent) -> Option<Logged> {
    None
}

#[test]
fn a_warm_up_that_shows_a_view_focused_at_start_leaves_the_focus_on_the_main_control() {
    let mut app = KitApp::new(KitParts {
        model: TextAreaShownByWarmUp::default(),
        make_values: text_area_shown_value,
        stamp_values: stamp_text_area_shown,
        root: text_area_shown_by_the_warm_up,
        apply: |model, _| model,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(400.0, 300.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));

    let warmed = app.warm_up_display_list(
        |model| {
            model.text_area_shown.set(true);
            Some((HostTime::default(), ()))
        },
        |model, (), _| model.text_area_shown.set(false),
    );
    app.draw_frame(frame_at(10));

    assert!(warmed.is_some());
    assert_eq!(FOCUS_TOLD.get(), Some(ControlId::new("root", 0)));
}
