use std::cell::Cell;

use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Size, Vector};
use host_contract::{
    App, ClipboardContent, ClipboardRepresentation, EventOutcome, Haptic, Haptics, HostEvent,
    HostEventKind, HostRequest, Key, KeyEvent, KeyState, Modifiers, NamedKey, PLAIN_TEXT_FORMAT,
    PointerPhase, RequestId, ScrollAxis, ScrollBar, ScrollDelta, ScrollEvent, ScrollPhase,
    Scroller, ScrollerMove, ScrollerName, ServiceRequest, ServiceResult,
};
use interface_kit::{
    Alignment, ControlDescriptions, ControlId, ControlState, DescribesControls, DrawContext,
    KitApp, KitParts, Leaf, LeafContext, Placing, Role, Style, View, WrappedControl, button,
    column, leaf, row, wrapped,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::mouse;
use crate::view_tree::{at, frame_at, never_kept, rect, sized, state, stopped_clock};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Logged {
    Pressed(&'static str),
    Key(&'static str),
    App,
    Pasted(String),
    Scrolled(&'static str),
    Reply,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Log(Vec<Logged>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Model {
    log: Log,
}

#[derive(Clone, Copy)]
pub struct Values {
    pub log: Reactive<Log>,
}

fn make_values(model: &Model) -> Values {
    Values {
        log: Reactive::new("log", model.log.clone()),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.log.set(model.log.clone());
}

fn apply(mut model: Model, action: Logged) -> Model {
    model.log.0.push(action);
    model
}

fn app_keys(_: &Model, event: &HostEvent) -> Option<Logged> {
    match &event.kind {
        HostEventKind::Key(key) if key.key == Key::Character("n".to_owned()) => Some(Logged::App),
        HostEventKind::ServiceReply { .. } => Some(Logged::Reply),
        _ => None,
    }
}

pub fn started(
    root: fn(&Values) -> View<Logged>,
    haptics: Haptics,
) -> KitApp<Model, Values, Logged> {
    set_time_limit_clock(stopped_clock);
    let mut app = KitApp::new(KitParts {
        model: Model::default(),
        make_values,
        stamp_values,
        root,
        apply,
        other_events: app_keys,
        keeps_last_frame: never_kept,
    });
    let mut host_state = state(Size::new(400.0, 300.0), 1.0);
    host_state.abilities.haptics = haptics;
    app.handle_event(at(0, HostEventKind::Started(host_state)));
    app.draw_frame(frame_at(0));
    app
}

const fn key_event(key: Key, modifiers: Modifiers) -> KeyEvent {
    KeyEvent {
        key,
        state: KeyState::Pressed,
        repeat: false,
        modifiers,
        text: None,
    }
}

pub fn press_key(app: &mut KitApp<Model, Values, Logged>, millis: u64, key: Key) -> EventOutcome {
    app.handle_event(at(
        millis,
        HostEventKind::Key(key_event(key, Modifiers::NONE)),
    ))
}

fn press_pointer(app: &mut KitApp<Model, Values, Logged>, millis: u64, x: f32, y: f32) {
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(mouse(PointerPhase::Down, x, y)),
    ));
}

pub fn letter(letter: &str) -> Key {
    Key::Character(letter.to_owned())
}

pub const fn tab() -> Key {
    Key::Named(NamedKey::Tab)
}

fn log_words(log: &Log) -> String {
    if log.0.is_empty() {
        return "nothing".to_owned();
    }
    log.0
        .iter()
        .map(|logged| format!("{logged:?}"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn log_view(values: &Values) -> View<Logged> {
    column(())
        .named("log")
        .style(sized(10.0, 10.0))
        .describe(Role::Text, values.log.map(log_words))
}

pub fn logged(app: &KitApp<Model, Values, Logged>) -> String {
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.id == ControlId::new("log", 0))
        .expect("the log is described")
        .label
        .clone()
}

fn focused(descriptions: &ControlDescriptions) -> Vec<&'static str> {
    descriptions
        .as_slice()
        .iter()
        .filter(|description| description.states.contains(ControlState::Focused))
        .map(|description| description.id.control)
        .collect()
}

pub const BUTTON: Style = sized(60.0, 20.0);

fn three_buttons(values: &Values) -> View<Logged> {
    column((
        row((
            button("A")
                .named("a")
                .style(BUTTON)
                .describe(Role::Button, "A")
                .on_press(Logged::Pressed("a")),
            button("B")
                .named("b")
                .style(BUTTON)
                .describe(Role::Button, "B")
                .on_press(Logged::Pressed("b")),
        ))
        .named("pair")
        .describe(Role::Text, "Pair"),
        button("C")
            .named("c")
            .style(BUTTON)
            .describe(Role::Button, "C")
            .on_press(Logged::Pressed("c")),
        log_view(values),
    ))
    .style(Style {
        align_children: Alignment::Start,
        ..Style::COLUMN
    })
}

#[test]
fn tab_moves_the_focus_among_the_described_views_in_tree_order_and_round() {
    let mut app = started(three_buttons, Haptics::NotPlayed);
    let mut order = vec![focused(&app.control_descriptions())];

    for millis in [10, 20, 30, 40] {
        assert_eq!(press_key(&mut app, millis, tab()), EventOutcome::Handled);
        order.push(focused(&app.control_descriptions()));
    }

    assert_eq!(
        order,
        vec![vec![], vec!["a"], vec!["b"], vec!["c"], vec!["a"]]
    );
}

#[test]
fn the_views_are_described_in_tree_order_each_inside_the_nearest_described_view_around_it() {
    let app = started(three_buttons, Haptics::NotPlayed);
    let descriptions = app.control_descriptions();

    let described: Vec<_> = descriptions
        .as_slice()
        .iter()
        .map(|description| {
            (
                description.id.control,
                description.parent.map(|parent| parent.control),
                description.role,
                description.label.as_str(),
                description.rect,
            )
        })
        .collect();
    assert_eq!(
        described,
        vec![
            (
                "pair",
                None,
                Role::Text,
                "Pair",
                rect(0.0, 0.0, 120.0, 20.0)
            ),
            (
                "a",
                Some("pair"),
                Role::Button,
                "A",
                rect(0.0, 0.0, 60.0, 20.0)
            ),
            (
                "b",
                Some("pair"),
                Role::Button,
                "B",
                rect(60.0, 0.0, 60.0, 20.0)
            ),
            ("c", None, Role::Button, "C", rect(0.0, 20.0, 60.0, 20.0)),
            (
                "log",
                None,
                Role::Text,
                "nothing",
                rect(0.0, 40.0, 10.0, 10.0)
            ),
        ]
    );
}

#[test]
fn return_presses_the_focused_view_and_a_key_no_view_takes_reaches_the_app_s_actions() {
    let mut app = started(three_buttons, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());
    press_key(&mut app, 20, tab());

    let on_return = press_key(&mut app, 30, Key::Named(NamedKey::Enter));
    let on_n = press_key(&mut app, 40, letter("n"));
    let on_x = press_key(&mut app, 50, letter("x"));

    assert_eq!(
        (on_return, on_n, on_x),
        (
            EventOutcome::Handled,
            EventOutcome::Handled,
            EventOutcome::Ignored
        )
    );
    assert_eq!(logged(&app), "Pressed(\"b\"), App");
}

fn inner_keys(key: &KeyEvent) -> Option<Logged> {
    (key.key == Key::Character("i".to_owned())).then_some(Logged::Key("inner"))
}

fn outer_keys(key: &KeyEvent) -> Option<Logged> {
    (key.key == Key::Character("o".to_owned()) || key.key == Key::Character("i".to_owned()))
        .then_some(Logged::Key("outer"))
}

fn nested_keys(values: &Values) -> View<Logged> {
    column((
        column((button("Inner")
            .named("inner")
            .style(BUTTON)
            .describe(Role::Button, "Inner"),))
        .named("middle")
        .on_key(inner_keys),
        log_view(values),
    ))
    .named("outer")
    .on_key(outer_keys)
}

#[test]
fn a_key_goes_to_the_focused_view_then_up_through_its_parents_then_to_the_app_s_actions() {
    let mut app = started(nested_keys, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());

    press_key(&mut app, 20, letter("i"));
    press_key(&mut app, 30, letter("o"));
    press_key(&mut app, 40, letter("n"));

    assert_eq!(logged(&app), "Key(\"inner\"), Key(\"outer\"), App");
}

#[test]
fn a_key_with_the_focus_on_the_main_control_goes_to_the_root_view_then_to_the_app_s_actions() {
    let mut app = started(nested_keys, Haptics::NotPlayed);

    press_key(&mut app, 10, letter("o"));
    press_key(&mut app, 20, letter("i"));
    press_key(&mut app, 30, letter("n"));

    assert_eq!(logged(&app), "Key(\"outer\"), Key(\"outer\"), App");
}

fn root_named_as_a_view_inside(values: &Values) -> View<Logged> {
    column((
        column(()).style(BUTTON).describe(Role::Button, "Inner"),
        log_view(values),
    ))
}

#[test]
fn a_described_view_with_the_main_control_s_id_fails_when_the_kit_gathers_the_descriptions() {
    let mut app = started(root_named_as_a_view_inside, Haptics::NotPlayed);

    let message = crate::panic_message(|| {
        press_key(&mut app, 10, tab());
    });

    assert_eq!(
        message,
        "a view inside the root describes the control `column` part 0, the root's own id and the keyboard focus's main \
         control: a described view needs a name of its own"
    );
}

thread_local! {
    static PASTE_ASKED: Cell<Option<RequestId>> = const { Cell::new(None) };
}

struct Paster {
    name: &'static str,
}

impl Leaf<Logged> for Paster {
    fn measure(&self) -> Size {
        Size::new(50.0, 20.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn key(&self, key: &KeyEvent, context: &mut LeafContext<'_, Logged>) -> EventOutcome {
        if key.key == Key::Character("s".to_owned()) {
            context.request(HostRequest::SetScroller(Scroller {
                name: ScrollerName(self.name),
                axis: ScrollAxis::Vertical,
                region: rect(0.0, 0.0, 50.0, 20.0),
                extent: 100.0,
                scroller_offset: 0.0,
                scroll_bar: ScrollBar::Hidden,
                moved: ScrollerMove::KeepMotion,
            }));
            return EventOutcome::Handled;
        }
        if key.key != Key::Named(NamedKey::Enter) {
            return EventOutcome::Ignored;
        }
        let id = context.ask(ServiceRequest::ReadClipboard {
            formats: vec![PLAIN_TEXT_FORMAT.to_owned()],
        });
        PASTE_ASKED.set(Some(id));
        EventOutcome::Handled
    }

    fn reply(&self, id: RequestId, result: &ServiceResult, context: &mut LeafContext<'_, Logged>) {
        if PASTE_ASKED.get() != Some(id) {
            return;
        }
        if let ServiceResult::ClipboardRead(content) = result {
            let text = content
                .representations
                .first()
                .map(|representation| String::from_utf8_lossy(&representation.bytes).into_owned())
                .unwrap_or_default();
            context.send(Logged::Pasted(format!("{} {text}", self.name)));
        }
    }

    fn scroll(&self, scroll: &ScrollEvent, context: &mut LeafContext<'_, Logged>) -> EventOutcome {
        if scroll.position.x < 0.0 || scroll.position.x >= 50.0 {
            return EventOutcome::Ignored;
        }
        context.send(Logged::Scrolled(self.name));
        EventOutcome::Handled
    }

    fn describe(&self, descriptions: &mut interface_kit::ControlDescriptions) {
        descriptions.push(interface_kit::ControlDescription {
            id: ControlId::new(self.name, 0),
            parent: None,
            role: Role::TextField,
            label: self.name.to_owned(),
            value: None,
            rect: rect(0.0, 0.0, 50.0, 20.0),
            states: interface_kit::ControlStates::NONE,
            place_in_set: None,
            problem: None,
        });
    }
}

fn pasters(values: &Values) -> View<Logged> {
    column((
        row((
            leaf("first paster", Paster { name: "first" }),
            leaf("second paster", Paster { name: "second" }),
        )),
        log_view(values),
    ))
}

fn clipboard_text(text: &str) -> ClipboardContent {
    ClipboardContent {
        representations: vec![ClipboardRepresentation {
            format: PLAIN_TEXT_FORMAT.to_owned(),
            bytes: text.as_bytes().to_vec(),
        }],
    }
}

#[test]
fn a_leaf_s_request_is_drained_and_its_reply_reaches_that_leaf() {
    let mut app = started(pasters, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());
    press_key(&mut app, 20, tab());
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests.clear();

    press_key(&mut app, 30, Key::Named(NamedKey::Enter));
    app.drain_requests(&mut requests);
    app.handle_event(at(
        40,
        HostEventKind::ServiceReply {
            id: RequestId(1 << 32),
            result: ServiceResult::ClipboardRead(clipboard_text("Hello")),
        },
    ));

    assert_eq!(
        requests,
        vec![HostRequest::Service {
            id: RequestId(1 << 32),
            service: ServiceRequest::ReadClipboard {
                formats: vec![PLAIN_TEXT_FORMAT.to_owned()],
            },
        }]
    );
    assert_eq!(logged(&app), "Pasted(\"second Hello\")");
}

#[test]
fn a_leaf_s_scroller_is_moved_from_its_own_coordinates_into_the_app_area() {
    let mut app = started(pasters, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());
    press_key(&mut app, 20, tab());

    press_key(&mut app, 30, letter("s"));
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    let regions: Vec<_> = requests
        .into_iter()
        .filter_map(|request| match request {
            HostRequest::SetScroller(scroller) => Some((scroller.name, scroller.region)),
            _ => None,
        })
        .collect();
    assert_eq!(
        regions,
        vec![(ScrollerName("second"), rect(50.0, 0.0, 50.0, 20.0))]
    );
}

#[test]
fn a_reply_the_kit_did_not_ask_for_goes_to_the_app_s_handler() {
    let mut app = started(pasters, Haptics::NotPlayed);

    let outcome = app.handle_event(at(
        10,
        HostEventKind::ServiceReply {
            id: RequestId(7),
            result: ServiceResult::ClipboardWritten,
        },
    ));

    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(logged(&app), "Reply");
}

const fn scroll_at(x: f32, y: f32) -> HostEventKind {
    HostEventKind::Scroll(ScrollEvent {
        delta: ScrollDelta::Pixels(Vector::new(0.0, 10.0)),
        phase: ScrollPhase::Wheel,
        position: Point::new(x, y),
        modifiers: Modifiers::NONE,
    })
}

#[test]
fn a_scroll_goes_to_the_leaf_under_the_pointer_in_its_own_coordinates() {
    let mut app = started(pasters, Haptics::NotPlayed);

    let on_second = app.handle_event(at(10, scroll_at(60.0, 10.0)));
    let on_nothing = app.handle_event(at(20, scroll_at(300.0, 10.0)));

    assert_eq!(
        (on_second, on_nothing),
        (EventOutcome::Handled, EventOutcome::Ignored)
    );
    assert_eq!(logged(&app), "Scrolled(\"second\")");
}

#[test]
fn a_leaf_describes_itself_moved_into_the_app_area() {
    let app = started(pasters, Haptics::NotPlayed);

    let second = app
        .control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.id == ControlId::new("second", 0))
        .map(|description| description.rect);

    assert_eq!(second, Some(rect(50.0, 0.0, 50.0, 20.0)));
}

fn haptic_button(values: &Values) -> View<Logged> {
    column((
        button("Arm")
            .named("arm")
            .describe(Role::Button, "Arm")
            .style(BUTTON)
            .on_press(Logged::Pressed("arm"))
            .haptic_on_press(Haptic::Armed),
        log_view(values),
    ))
}

fn service_requests(app: &mut KitApp<Model, Values, Logged>) -> Vec<ServiceRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
        .into_iter()
        .filter_map(|request| match request {
            HostRequest::Service { service, .. } => Some(service),
            _ => None,
        })
        .collect()
}

#[test]
fn a_press_on_a_view_with_a_haptic_asks_a_host_that_plays_haptics_to_play_it() {
    let mut playing = started(haptic_button, Haptics::Played);
    let mut silent = started(haptic_button, Haptics::NotPlayed);

    press_pointer(&mut playing, 10, 10.0, 10.0);
    press_pointer(&mut silent, 10, 10.0, 10.0);

    assert_eq!(
        service_requests(&mut playing),
        vec![ServiceRequest::PlayHaptic(Haptic::Armed)]
    );
    assert_eq!(service_requests(&mut silent), vec![]);
    assert_eq!(logged(&playing), "Pressed(\"arm\")");
}

#[test]
fn return_on_a_focused_view_with_a_haptic_plays_it_as_a_press_of_the_pointer_does() {
    let mut app = started(haptic_button, Haptics::Played);
    press_key(&mut app, 10, tab());

    press_key(&mut app, 20, Key::Named(NamedKey::Enter));

    assert_eq!(
        service_requests(&mut app),
        vec![ServiceRequest::PlayHaptic(Haptic::Armed)]
    );
    assert_eq!(logged(&app), "Pressed(\"arm\")");
}

#[test]
fn the_reply_to_the_kit_s_own_haptic_is_taken_and_never_reaches_the_app_s_handler() {
    let mut app = started(haptic_button, Haptics::Played);
    press_pointer(&mut app, 10, 10.0, 10.0);

    let outcome = app.handle_event(at(
        20,
        HostEventKind::ServiceReply {
            id: RequestId(1 << 32),
            result: ServiceResult::HapticPlayed,
        },
    ));

    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(logged(&app), "Pressed(\"arm\")");
}

struct Field {
    name: &'static str,
}

impl Leaf<Logged> for Field {
    fn measure(&self) -> Size {
        Size::new(50.0, 20.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn takes_focus(&self) -> bool {
        true
    }

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        descriptions.push(interface_kit::ControlDescription {
            id: ControlId::new(self.name, 0),
            parent: None,
            role: Role::TextField,
            label: self.name.to_owned(),
            value: None,
            rect: rect(0.0, 0.0, 50.0, 20.0),
            states: interface_kit::ControlStates::NONE,
            place_in_set: None,
            problem: None,
        });
    }
}

struct PressTaker;

impl WrappedControl for PressTaker {
    fn handle_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        match &event.kind {
            HostEventKind::Pointer(pointer)
                if pointer.position.x >= 0.0
                    && pointer.position.x < 25.0
                    && pointer.position.y >= 0.0
                    && pointer.position.y < 20.0 =>
            {
                Some(EventOutcome::Handled)
            }
            _ => None,
        }
    }

    fn draw(&mut self, _: &mut DisplayList) {}

    fn hit_kind(&self, _: Point) -> host_contract::HitKind {
        host_contract::HitKind::Background
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}
}

fn covered_fields(values: &Values) -> View<Logged> {
    column((
        row((
            leaf("first field", Field { name: "first" }),
            leaf("second field", Field { name: "second" }),
        )),
        column(())
            .style(Style {
                placing: Placing::At(Point::new(25.0, 0.0)),
                ..sized(25.0, 20.0)
            })
            .on_press(Logged::Pressed("cover")),
        wrapped("press taker", PressTaker).style(Style {
            placing: Placing::At(Point::new(75.0, 0.0)),
            ..sized(25.0, 20.0)
        }),
        log_view(values),
    ))
}

#[test]
fn a_press_gives_the_focus_to_a_leaf_that_takes_it_only_when_nothing_over_the_leaf_took_the_press()
{
    let mut app = started(covered_fields, Haptics::NotPlayed);
    let mut focus_after_each_press = Vec::new();

    for (millis, x) in [(10, 60.0), (20, 40.0), (30, 10.0), (40, 80.0)] {
        app.draw_frame(frame_at(millis - 5));
        press_pointer(&mut app, millis, x, 10.0);
        focus_after_each_press.push(focused(&app.control_descriptions()));
    }

    assert_eq!(
        focus_after_each_press,
        vec![vec!["second"], vec!["second"], vec!["first"], vec!["first"]]
    );
    assert_eq!(logged(&app), "Pressed(\"cover\")");
}

fn same_names(values: &Values) -> View<Logged> {
    column((
        button("One").style(BUTTON).describe(Role::Button, "One"),
        button("Two").style(BUTTON).describe(Role::Button, "Two"),
        log_view(values),
    ))
}

#[test]
fn two_described_views_of_one_name_fail_when_the_kit_gathers_the_focus_stops() {
    let mut app = started(same_names, Haptics::NotPlayed);

    let message = crate::panic_message(|| {
        press_key(&mut app, 10, tab());
    });

    assert_eq!(
        message,
        "two views describe the control `button` part 0: a described view needs a name of its own"
    );
}

fn rings(display_list: &DisplayList, origin: Point, found: &mut Vec<Point>) {
    for item in display_list.items() {
        match item {
            DisplayItem::StrokePath { .. } => found.push(origin),
            DisplayItem::Group(group) => rings(
                &group.items,
                Point::new(origin.x + group.offset.x, origin.y + group.offset.y),
                found,
            ),
            _ => {}
        }
    }
}

#[test]
fn the_kit_draws_the_ring_around_the_view_a_key_focused_until_the_pointer_presses() {
    let mut app = started(three_buttons, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());
    app.draw_frame(frame_at(15));
    press_key(&mut app, 20, tab());
    let mut after_keys = Vec::new();
    rings(
        &app.draw_frame(frame_at(30)).display_list,
        Point::new(0.0, 0.0),
        &mut after_keys,
    );
    let drawn_again_by_keys = app.drawn_again().to_vec();

    press_pointer(&mut app, 40, 300.0, 200.0);
    let mut after_press = Vec::new();
    rings(
        &app.draw_frame(frame_at(50)).display_list,
        Point::new(0.0, 0.0),
        &mut after_press,
    );

    assert_eq!(after_keys, vec![Point::new(60.0, 0.0)]);
    assert_eq!(drawn_again_by_keys, vec!["a", "b"]);
    assert_eq!(after_press, vec![]);
    assert_eq!(focused(&app.control_descriptions()), vec!["b"]);
}
