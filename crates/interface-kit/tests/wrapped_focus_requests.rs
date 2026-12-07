use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    App, Capitalize, HitKind, HostEvent, HostEventKind, HostRequest, InputContentType, Key,
    KeyEvent, KeyState, Modifiers, NamedKey, PointerPhase, ReturnKey, TextInputRequest,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, FocusCause,
    FocusRequest, FocusSeen, KitApp, KitParts, Leaf, ListRows, Role, TextFieldEvents,
    TextFieldLook, TextFieldShape, View, button, column, leaf, text_field, views_by_key, wrapped,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::mouse;
use crate::view_tree::{BUTTON_STYLE, at, frame_at, never_kept, state, stopped_clock};
use crate::views_among_wrapped::{
    FOCUS_ASKED, Model, PRESSED, Taker, VIEWS_SEEN, Values, key, placed, pointer, started,
    started_with,
};

fn last_focus_seen() -> FocusSeen {
    VIEWS_SEEN
        .with_borrow(|seen| seen.last().map(|views| views.focus))
        .expect("the ground is told of the views")
}

#[test]
fn a_wrapped_control_is_told_the_kit_s_focus_after_a_tab_moves_it_to_a_view() {
    let mut app = started();

    key(&mut app, 10, NamedKey::Tab);

    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("the button", 0),
            ring_shows: true,
        }
    );
}

#[test]
fn a_wrapped_control_is_told_the_kit_s_focus_after_a_press_moves_it_to_a_view() {
    let mut app = started_with(field_over_wrapped);
    let before = last_focus_seen();

    pointer(&mut app, 10, PointerPhase::Down, 50.0, 30.0);
    pointer(&mut app, 20, PointerPhase::Up, 50.0, 30.0);

    assert_eq!(before.focused, ControlId::new("root", 0));
    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("search field", 0),
            ring_shows: false,
        }
    );
}

fn ask_for_focus(app: &mut KitApp<Model, Values, &'static str>, millis: u64, asked: FocusRequest) {
    FOCUS_ASKED.with_borrow_mut(|request| *request = Some(asked));
    app.handle_event(at(millis, HostEventKind::Wake));
}

fn rings_drawn(display_list: &DisplayList) -> usize {
    display_list
        .items()
        .iter()
        .map(|item| match item {
            drawing::DisplayItem::StrokePath { .. } => 1,
            drawing::DisplayItem::Group(group) => rings_drawn(&group.items),
            drawing::DisplayItem::Clip { items, .. } => rings_drawn(items),
            _ => 0,
        })
        .sum()
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_on_a_view_by_a_key_sends_the_next_key_there_and_shows_the_ring()
 {
    let mut app = started();

    ask_for_focus(
        &mut app,
        10,
        FocusRequest::MoveTo {
            control: ControlId::new("the button", 0),
            cause: FocusCause::Key,
        },
    );
    let told = last_focus_seen();
    let frame = app.draw_frame(frame_at(15));
    key(&mut app, 20, NamedKey::Enter);

    assert_eq!(
        told,
        FocusSeen {
            focused: ControlId::new("the button", 0),
            ring_shows: true,
        }
    );
    assert_eq!(rings_drawn(&frame.display_list), 1);
    assert_eq!(PRESSED.with_borrow(Clone::clone), vec!["button"]);
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_on_a_view_by_a_press_hides_the_ring() {
    let mut app = started();
    key(&mut app, 10, NamedKey::Tab);

    ask_for_focus(
        &mut app,
        20,
        FocusRequest::MoveTo {
            control: ControlId::new("the button", 0),
            cause: FocusCause::Pointer,
        },
    );
    let frame = app.draw_frame(frame_at(30));

    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("the button", 0),
            ring_shows: false,
        }
    );
    assert_eq!(rings_drawn(&frame.display_list), 0);
}

fn two_buttons_over_wrapped(_: &Values) -> View<&'static str> {
    column((
        wrapped(
            "ground",
            Taker {
                name: "ground",
                size: Size::new(300.0, 200.0),
                hit: HitKind::Control,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
        column((
            button("Press")
                .named("the button")
                .style(BUTTON_STYLE)
                .describe(Role::Button, "Press")
                .on_press("button"),
            button("Other")
                .named("other button")
                .style(BUTTON_STYLE)
                .describe(Role::Button, "Other")
                .on_press("other"),
        ))
        .style(placed(20.0, 20.0, 100.0, 100.0)),
    ))
    .named("root")
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_for_the_app_after_a_tab_keeps_the_ring_showing() {
    let mut app = started_with(two_buttons_over_wrapped);
    key(&mut app, 10, NamedKey::Tab);

    ask_for_focus(
        &mut app,
        20,
        FocusRequest::MoveTo {
            control: ControlId::new("other button", 0),
            cause: FocusCause::App,
        },
    );
    let frame = app.draw_frame(frame_at(30));

    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("other button", 0),
            ring_shows: true,
        }
    );
    assert_eq!(rings_drawn(&frame.display_list), 1);
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_for_the_app_after_no_key_keeps_the_ring_hidden() {
    let mut app = started_with(two_buttons_over_wrapped);

    ask_for_focus(
        &mut app,
        10,
        FocusRequest::MoveTo {
            control: ControlId::new("other button", 0),
            cause: FocusCause::App,
        },
    );
    let frame = app.draw_frame(frame_at(20));

    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("other button", 0),
            ring_shows: false,
        }
    );
    assert_eq!(rings_drawn(&frame.display_list), 0);
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_on_a_control_no_view_describes_leaves_it_where_it_was()
{
    let mut app = started();
    key(&mut app, 10, NamedKey::Tab);

    ask_for_focus(
        &mut app,
        20,
        FocusRequest::MoveTo {
            control: ControlId::new("nowhere", 0),
            cause: FocusCause::Key,
        },
    );

    assert_eq!(last_focus_seen().focused, ControlId::new("the button", 0));
}

struct DisabledButton;

impl Leaf<&'static str> for DisabledButton {
    fn measure(&self) -> Size {
        Size::new(40.0, 20.0)
    }

    fn draw(&self, _: &interface_kit::DrawContext, _: &mut DisplayList) {}

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        descriptions.push(ControlDescription {
            id: ControlId::new("disabled button", 0),
            parent: None,
            role: Role::Button,
            label: "Off".to_owned(),
            value: None,
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(40.0, 20.0)),
            states: ControlStates::NONE.with(ControlState::Disabled),
            place_in_set: None,
            problem: None,
        });
    }
}

fn disabled_button_over_wrapped(_: &Values) -> View<&'static str> {
    column((
        wrapped(
            "ground",
            Taker {
                name: "ground",
                size: Size::new(300.0, 200.0),
                hit: HitKind::Control,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
        column((leaf("disabled button", DisabledButton),)).style(placed(20.0, 20.0, 40.0, 20.0)),
    ))
    .named("root")
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_on_a_disabled_control_leaves_it_where_it_was() {
    let mut app = started_with(disabled_button_over_wrapped);

    ask_for_focus(
        &mut app,
        10,
        FocusRequest::MoveTo {
            control: ControlId::new("disabled button", 0),
            cause: FocusCause::Key,
        },
    );

    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("root", 0),
            ring_shows: false,
        }
    );
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_at_start_gives_it_back_to_the_main_control_when_no_view_is_focused_at_start()
 {
    let mut app = started();
    key(&mut app, 10, NamedKey::Tab);

    ask_for_focus(
        &mut app,
        20,
        FocusRequest::BackToStart {
            cause: FocusCause::Key,
        },
    );

    assert_eq!(last_focus_seen().focused, ControlId::new("root", 0));
}

fn button_focused_at_start(_: &Values) -> View<&'static str> {
    column((
        wrapped(
            "ground",
            Taker {
                name: "ground",
                size: Size::new(300.0, 200.0),
                hit: HitKind::Control,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
        column((button("Press")
            .named("the button")
            .style(BUTTON_STYLE)
            .describe(Role::Button, "Press")
            .focused_at_start()
            .on_press("button"),))
        .style(placed(20.0, 20.0, 100.0, 40.0)),
    ))
    .named("root")
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_at_start_gives_it_back_to_the_view_focused_at_start() {
    let mut app = started_with(button_focused_at_start);
    ask_for_focus(
        &mut app,
        10,
        FocusRequest::MoveTo {
            control: ControlId::new("root", 0),
            cause: FocusCause::App,
        },
    );
    let moved_away = last_focus_seen().focused;

    ask_for_focus(
        &mut app,
        20,
        FocusRequest::BackToStart {
            cause: FocusCause::App,
        },
    );

    assert_eq!(moved_away, ControlId::new("root", 0));
    assert_eq!(last_focus_seen().focused, ControlId::new("the button", 0));
}

const fn search_finished(_: interface_kit::FieldEnd) -> &'static str {
    "finished"
}

fn field_over_wrapped(_: &Values) -> View<&'static str> {
    column((
        wrapped(
            "ground",
            Taker {
                name: "ground",
                size: Size::new(300.0, 200.0),
                hit: HitKind::Control,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
        column((text_field(
            "search field",
            "Search",
            TextFieldLook {
                shape: TextFieldShape::Rounded,
                leading: None,
                placeholder: "Search".to_owned(),
            },
            TextFieldEvents {
                edited: |_| "edited",
                finished: search_finished,
            },
        )
        .style(placed(0.0, 0.0, 120.0, 28.0)),))
        .style(placed(20.0, 20.0, 120.0, 28.0)),
    ))
    .named("root")
}

fn text_input_drained(app: &mut KitApp<Model, Values, &'static str>) -> Vec<TextInputRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
        .into_iter()
        .filter_map(|request| match request {
            HostRequest::TextInput(text_input) => Some(text_input),
            _ => None,
        })
        .collect()
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_on_a_text_field_and_off_it_starts_and_stops_the_host_s_text_input()
 {
    let mut app = started_with(field_over_wrapped);
    text_input_drained(&mut app);

    ask_for_focus(
        &mut app,
        10,
        FocusRequest::MoveTo {
            control: ControlId::new("search field", 0),
            cause: FocusCause::App,
        },
    );
    let onto_field = text_input_drained(&mut app);
    let told = last_focus_seen().focused;
    ask_for_focus(
        &mut app,
        20,
        FocusRequest::BackToStart {
            cause: FocusCause::App,
        },
    );
    let off_field = text_input_drained(&mut app);

    assert_eq!(told, ControlId::new("search field", 0));
    assert_eq!(
        onto_field,
        vec![
            TextInputRequest::Start {
                content_type: InputContentType {
                    multiline: false,
                    autocorrect: false,
                    spellcheck: false,
                    capitalize: Capitalize::None,
                    return_key: ReturnKey::Done,
                },
                scroller: None,
            },
            TextInputRequest::RaiseKeyboard,
        ]
    );
    assert_eq!(off_field, vec![TextInputRequest::Stop]);
}

thread_local! {
    static APPLIED: std::cell::RefCell<Vec<Opening>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opening {
    OpenSearch,
    AskForOther,
    Pressed,
    Edited,
    Finished,
}

#[derive(Debug)]
struct SearchModel {
    search_open: bool,
}

#[derive(Clone, Copy, Debug)]
struct SearchValues {
    search_fields: Reactive<Vec<u64>>,
}

#[derive(Clone, Copy, Debug)]
struct NoProps;

fn search_field_view(_: u64, _: Reactive<u64>, _: NoProps) -> View<Opening> {
    text_field(
        "search field",
        "Search",
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: "Search".to_owned(),
        },
        TextFieldEvents {
            edited: |_| Opening::Edited,
            finished: |_| Opening::Finished,
        },
    )
    .style(placed(0.0, 0.0, 120.0, 28.0))
}

fn search_over_wrapped(values: &SearchValues) -> View<Opening> {
    column((
        wrapped(
            "ground",
            Taker {
                name: "ground",
                size: Size::new(300.0, 200.0),
                hit: HitKind::Control,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
        column((
            button("Press")
                .named("the button")
                .style(BUTTON_STYLE)
                .describe(Role::Button, "Press")
                .on_press(Opening::Pressed),
            button("Other")
                .named("other button")
                .style(BUTTON_STYLE)
                .describe(Role::Button, "Other")
                .on_press(Opening::Pressed),
        ))
        .style(placed(20.0, 100.0, 100.0, 80.0)),
        views_by_key(
            "search fields",
            values.search_fields,
            ListRows {
                key_of: |key: &u64| *key,
                props: NoProps,
                set_up: search_field_view,
                on_press: None,
                on_menu: None,
            },
        )
        .style(placed(20.0, 20.0, 120.0, 28.0)),
    ))
    .named("root")
}

fn apply_opening(model: SearchModel, action: Opening) -> SearchModel {
    APPLIED.with_borrow_mut(|applied| applied.push(action));
    match action {
        Opening::OpenSearch => SearchModel { search_open: true },
        Opening::AskForOther => {
            FOCUS_ASKED.with_borrow_mut(|request| {
                *request = Some(FocusRequest::MoveTo {
                    control: ControlId::new("other button", 0),
                    cause: FocusCause::App,
                });
            });
            model
        }
        Opening::Pressed | Opening::Edited | Opening::Finished => model,
    }
}

const fn wake_opens_search_and_home_asks_for_the_other_button(
    _: &SearchModel,
    event: &HostEvent,
) -> Option<Opening> {
    match &event.kind {
        HostEventKind::Wake => Some(Opening::OpenSearch),
        HostEventKind::Key(KeyEvent {
            key: Key::Named(NamedKey::Home),
            ..
        }) => Some(Opening::AskForOther),
        _ => None,
    }
}

fn search_started() -> KitApp<SearchModel, SearchValues, Opening> {
    set_time_limit_clock(stopped_clock);
    let mut app = KitApp::new(KitParts {
        model: SearchModel { search_open: false },
        make_values: |_| SearchValues {
            search_fields: Reactive::new("search fields", Vec::new()),
        },
        stamp_values: |model, values| {
            let fields = if model.search_open {
                vec![1]
            } else {
                Vec::new()
            };
            values.search_fields.set(fields);
        },
        root: search_over_wrapped,
        apply: apply_opening,
        other_events: wake_opens_search_and_home_asks_for_the_other_button,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(300.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

const fn search_field_asked() -> FocusRequest {
    FocusRequest::MoveTo {
        control: ControlId::new("search field", 0),
        cause: FocusCause::App,
    }
}

fn open_search(
    app: &mut KitApp<SearchModel, SearchValues, Opening>,
    millis: u64,
    asked: Option<FocusRequest>,
) {
    FOCUS_ASKED.with_borrow_mut(|request| *request = asked);
    app.handle_event(at(millis, HostEventKind::Wake));
}

fn search_key(app: &mut KitApp<SearchModel, SearchValues, Opening>, millis: u64, named: NamedKey) {
    app.handle_event(at(
        millis,
        HostEventKind::Key(KeyEvent {
            key: Key::Named(named),
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
            text: None,
        }),
    ));
}

fn search_text_input_drained(
    app: &mut KitApp<SearchModel, SearchValues, Opening>,
) -> Vec<TextInputRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
        .into_iter()
        .filter_map(|request| match request {
            HostRequest::TextInput(text_input) => Some(text_input),
            _ => None,
        })
        .collect()
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_on_a_field_the_same_event_shows_gives_it_the_focus_text_input_and_the_next_key()
 {
    let mut app = search_started();
    search_text_input_drained(&mut app);

    open_search(&mut app, 10, Some(search_field_asked()));
    let told = last_focus_seen().focused;
    let text_input = search_text_input_drained(&mut app);
    search_key(&mut app, 20, NamedKey::Enter);

    assert_eq!(told, ControlId::new("search field", 0));
    assert_eq!(
        text_input.first(),
        Some(&TextInputRequest::Start {
            content_type: InputContentType {
                multiline: false,
                autocorrect: false,
                spellcheck: false,
                capitalize: Capitalize::None,
                return_key: ReturnKey::Done,
            },
            scroller: None,
        })
    );
    assert_eq!(
        APPLIED.with_borrow(Clone::clone),
        vec![Opening::OpenSearch, Opening::Finished]
    );
}

fn requests_drained(app: &mut KitApp<SearchModel, SearchValues, Opening>) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_while_actions_are_applied_asks_for_a_frame_that_moves_it()
 {
    let mut app = search_started();
    requests_drained(&mut app);

    search_key(&mut app, 10, NamedKey::Home);
    let focused_after_key = last_focus_seen().focused;
    let requests = requests_drained(&mut app);
    app.draw_frame(frame_at(30));

    assert_eq!(
        APPLIED.with_borrow(Clone::clone),
        vec![Opening::AskForOther]
    );
    assert_eq!(focused_after_key, ControlId::new("root", 0));
    assert!(requests.contains(&HostRequest::Frame));
    assert_eq!(last_focus_seen().focused, ControlId::new("other button", 0));
}

#[test]
fn a_waiting_focus_request_is_replaced_by_a_newer_one() {
    let mut app = search_started();
    FOCUS_ASKED.with_borrow_mut(|request| *request = Some(search_field_asked()));
    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Move, 290.0, 190.0)),
    ));

    open_search(
        &mut app,
        20,
        Some(FocusRequest::MoveTo {
            control: ControlId::new("the button", 0),
            cause: FocusCause::App,
        }),
    );
    let told = last_focus_seen().focused;
    app.draw_frame(frame_at(30));

    assert_eq!(told, ControlId::new("the button", 0));
    assert_eq!(last_focus_seen().focused, ControlId::new("the button", 0));
}

#[test]
fn a_waiting_focus_request_ends_with_the_next_frame_that_does_not_show_its_control() {
    let mut app = search_started();
    FOCUS_ASKED.with_borrow_mut(|request| *request = Some(search_field_asked()));
    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Move, 290.0, 190.0)),
    ));
    let requests = requests_drained(&mut app);
    app.draw_frame(frame_at(20));

    open_search(&mut app, 30, None);
    app.draw_frame(frame_at(40));

    assert!(requests.contains(&HostRequest::Frame));
    assert_eq!(last_focus_seen().focused, ControlId::new("root", 0));
}
