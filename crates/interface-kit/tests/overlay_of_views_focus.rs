use geometry::Point;
use host_contract::{
    App, Haptics, HostEventKind, Key, KeyEvent, NamedKey, PointerPhase, RequestId, ServiceResult,
};
use interface_kit::{
    ControlId, KitApp, Length, Placing, Role, Style, View, button, column, shown_when,
};
use reactive_values::Reactive;

use crate::support::{mouse_at, outlines_of_focus_rings};
use crate::view_tree::logged_app::{
    BUTTON, Log, Logged, Model, Values, focused, letter, log_view, logged, press_key, started, tab,
};
use crate::view_tree::{at, frame_at, sized};

const WHOLE_AREA: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

#[derive(Clone, Copy)]
struct NoProps;

fn close_not_pressed(log: &Log) -> bool {
    !log.holds(&Logged::Pressed("close"))
}

const fn log_left_and_typed(key: &KeyEvent) -> Option<Logged> {
    match key.key {
        Key::Named(NamedKey::ArrowLeft) => Some(Logged::Key("left")),
        Key::Character(_) => Some(Logged::Key("typed")),
        Key::Named(_) => None,
    }
}

fn overlay_with_close(_: NoProps) -> View<Logged> {
    column((button("Close")
        .named("close")
        .style(BUTTON)
        .describe(Role::Button, "Close")
        .on_press(Logged::Pressed("close")),))
    .style(WHOLE_AREA)
}

fn text_area_under_an_overlay(values: &Values) -> View<Logged> {
    column((
        column(())
            .named("text area")
            .style(sized(200.0, 100.0))
            .describe(Role::TextArea, "Notes")
            .on_key(log_left_and_typed)
            .focused_at_start(),
        log_view(values),
    ))
    .named("root")
    .overlay(
        values.log.map(close_not_pressed),
        "overlay",
        NoProps,
        overlay_with_close,
    )
}

fn click_close(app: &mut KitApp<Model, Values, Logged>, millis: u64) {
    mouse_at(app, millis, PointerPhase::Down, 10.0, 10.0);
    mouse_at(app, millis, PointerPhase::Up, 10.0, 10.0);
    app.draw_frame(frame_at(millis));
}

#[test]
fn an_arrow_no_view_of_an_overlay_takes_goes_to_the_focus_at_start_which_keeps_the_focus() {
    let mut app = started(text_area_under_an_overlay, Haptics::NotPlayed);
    press_key(&mut app, 10, Key::Named(NamedKey::ArrowLeft));
    click_close(&mut app, 20);
    press_key(&mut app, 30, letter("a"));

    assert_eq!(
        logged(&app),
        "Key(\"left\"), Pressed(\"close\"), Key(\"typed\")"
    );
}

#[test]
fn escape_under_an_open_overlay_leaves_the_focus_on_the_focus_at_start() {
    let mut app = started(text_area_under_an_overlay, Haptics::NotPlayed);
    press_key(&mut app, 10, Key::Named(NamedKey::Escape));
    click_close(&mut app, 20);
    press_key(&mut app, 30, letter("a"));

    assert_eq!(logged(&app), "Pressed(\"close\"), Key(\"typed\")");
}

#[test]
fn escape_gives_the_focus_back_from_an_overlay_s_view_and_takes_its_ring_away() {
    let mut app = started(text_area_under_an_overlay, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());
    let ringed = outlines_of_focus_rings(&app.draw_frame(frame_at(10))).len();
    press_key(&mut app, 20, Key::Named(NamedKey::Escape));
    let ringed_after = outlines_of_focus_rings(&app.draw_frame(frame_at(20))).len();
    press_key(&mut app, 30, letter("a"));

    assert_eq!((ringed, ringed_after), (1, 0));
    assert_eq!(logged(&app), "Key(\"typed\")");
}

const fn log_has_other_than_one_thing(log: &Log) -> bool {
    log.len() != 1
}

fn vanishing_button(_: NoProps) -> View<Logged> {
    button("Vanish")
        .named("vanishing")
        .style(BUTTON)
        .describe(Role::Button, "Vanish")
        .on_press(Logged::Pressed("vanishing"))
}

#[derive(Clone, Copy)]
struct LogProps {
    log: Reactive<Log>,
}

fn overlay_with_a_vanishing_button(props: LogProps) -> View<Logged> {
    column((shown_when(
        props.log.map(log_has_other_than_one_thing),
        "vanishing shown",
        NoProps,
        vanishing_button,
    ),))
    .style(WHOLE_AREA)
}

fn page_under_a_vanishing_button(values: &Values) -> View<Logged> {
    column((log_view(values),)).named("root").overlay(
        Reactive::new("overlay open", true),
        "overlay",
        LogProps { log: values.log },
        overlay_with_a_vanishing_button,
    )
}

#[test]
fn a_focused_view_mounted_again_inside_an_overlay_has_its_ring_again() {
    let mut app = started(page_under_a_vanishing_button, Haptics::NotPlayed);
    app.handle_event(at(5, HostEventKind::WindowFocus(true)));
    press_key(&mut app, 10, tab());
    let mut rings = vec![outlines_of_focus_rings(&app.draw_frame(frame_at(10))).len()];
    press_key(&mut app, 20, Key::Named(NamedKey::Enter));
    rings.push(outlines_of_focus_rings(&app.draw_frame(frame_at(20))).len());
    app.handle_event(at(
        30,
        HostEventKind::ServiceReply {
            id: RequestId(8),
            result: ServiceResult::HapticPlayed,
        },
    ));
    rings.push(outlines_of_focus_rings(&app.draw_frame(frame_at(30))).len());

    assert_eq!(focused(&app), vec![ControlId::new("vanishing", 0)]);
    assert_eq!(rings, vec![1, 0, 1]);
}

fn button_named_as_the_overlay_s_close(values: &Values) -> View<Logged> {
    column((
        button("Close")
            .named("close")
            .style(BUTTON)
            .describe(Role::Button, "Close"),
        log_view(values),
    ))
    .named("root")
    .overlay(
        Reactive::new("overlay open", true),
        "overlay",
        NoProps,
        overlay_with_close,
    )
}

#[test]
#[should_panic(expected = "two views describe the control `close` part 0")]
fn a_view_of_an_overlay_named_as_a_view_of_the_page_is_refused_at_tab() {
    let mut app = started(button_named_as_the_overlay_s_close, Haptics::NotPlayed);

    press_key(&mut app, 10, tab());
}
