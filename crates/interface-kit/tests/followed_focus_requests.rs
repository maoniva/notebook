use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    App, Capitalize, Haptics, HostEvent, HostEventKind, HostRequest, InputContentType, Key,
    KeyEvent, NamedKey, PointerPhase, ReturnKey, TextInputRequest,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, FocusCause,
    FocusRequest, FocusSeen, KitApp, KitParts, Leaf, ListRows, Role, TextFieldEvents,
    TextFieldLook, TextFieldShape, View, button, column, leaf, text_field, views_by_key,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::{key, mouse, mouse_at};
use crate::view_tree::logged_app::{BUTTON, Logged, Values, log_view, logged, started};
use crate::view_tree::{at, frame_at, never_kept, sized, state, stopped_clock};
use crate::views_follower::{
    ViewsFollower, ask_for_focus, first_views_seen, forget_views_seen,
    give_follower_a_focus_request, last_focus_seen,
};

fn press_button<A: Clone + Send + std::fmt::Debug + 'static>(pressed: A) -> View<A> {
    button("Press")
        .named("the button")
        .style(BUTTON)
        .describe(Role::Button, "Press")
        .on_press(pressed)
}

fn button_beside_follower(values: &Values) -> View<Logged> {
    column((
        leaf("views follower", ViewsFollower),
        press_button(Logged::Pressed("button")),
        log_view(values),
    ))
    .named("root")
}

#[test]
fn a_leaf_that_follows_the_views_is_told_what_the_views_describe_and_where_the_kit_s_focus_is() {
    let mut app = started(button_beside_follower, Haptics::NotPlayed);
    forget_views_seen();

    key(&mut app, 10, NamedKey::Tab);

    let told = first_views_seen();
    assert_eq!(told.focus.focused, ControlId::new("the button", 0));
    assert_eq!(
        told.descriptions
            .as_slice()
            .iter()
            .map(|description| description.id)
            .collect::<Vec<_>>(),
        vec![ControlId::new("the button", 0), ControlId::new("log", 0)]
    );
}

#[test]
fn a_leaf_that_follows_the_views_is_told_the_kit_s_focus_after_a_tab_moves_it_to_a_view() {
    let mut app = started(button_beside_follower, Haptics::NotPlayed);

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
fn a_leaf_that_follows_the_views_is_told_the_kit_s_focus_after_a_press_moves_it_to_a_view() {
    let mut app = started(field_beside_follower, Haptics::NotPlayed);
    let before = last_focus_seen();

    mouse_at(&mut app, 10, PointerPhase::Down, 50.0, 70.0);
    mouse_at(&mut app, 20, PointerPhase::Up, 50.0, 70.0);

    assert_eq!(before.focused, ControlId::new("root", 0));
    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("search field", 0),
            ring_shows: false,
        }
    );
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
fn a_leaf_that_asks_for_the_focus_on_a_view_by_a_key_sends_the_next_key_there_and_shows_the_ring() {
    let mut app = started(button_beside_follower, Haptics::NotPlayed);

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
    assert_eq!(logged(&app), "Pressed(\"button\")");
}

#[test]
fn a_leaf_that_asks_for_the_focus_on_a_view_by_a_press_hides_the_ring() {
    let mut app = started(button_beside_follower, Haptics::NotPlayed);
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

fn two_buttons_beside_follower(_: &Values) -> View<Logged> {
    column((
        leaf("views follower", ViewsFollower),
        press_button(Logged::Pressed("button")),
        button("Other")
            .named("other button")
            .style(BUTTON)
            .describe(Role::Button, "Other")
            .on_press(Logged::Pressed("other")),
    ))
    .named("root")
}

#[test]
fn a_leaf_that_asks_for_the_focus_for_the_app_after_a_tab_keeps_the_ring_showing() {
    let mut app = started(two_buttons_beside_follower, Haptics::NotPlayed);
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
fn a_leaf_that_asks_for_the_focus_for_the_app_after_no_key_keeps_the_ring_hidden() {
    let mut app = started(two_buttons_beside_follower, Haptics::NotPlayed);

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
fn a_leaf_that_asks_for_the_focus_on_a_control_no_view_describes_leaves_it_where_it_was() {
    let mut app = started(button_beside_follower, Haptics::NotPlayed);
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

impl Leaf<Logged> for DisabledButton {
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

fn disabled_button_beside_follower(_: &Values) -> View<Logged> {
    column((
        leaf("views follower", ViewsFollower),
        leaf("disabled button", DisabledButton),
    ))
    .named("root")
}

#[test]
fn a_leaf_that_asks_for_the_focus_on_a_disabled_control_leaves_it_where_it_was() {
    let mut app = started(disabled_button_beside_follower, Haptics::NotPlayed);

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
fn a_leaf_that_asks_for_the_focus_at_start_gives_it_back_to_the_main_control_when_no_view_is_focused_at_start()
 {
    let mut app = started(button_beside_follower, Haptics::NotPlayed);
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

fn button_focused_at_start(_: &Values) -> View<Logged> {
    column((
        leaf("views follower", ViewsFollower),
        press_button(Logged::Pressed("button")).focused_at_start(),
    ))
    .named("root")
}

#[test]
fn a_leaf_that_asks_for_the_focus_at_start_gives_it_back_to_the_view_focused_at_start() {
    let mut app = started(button_focused_at_start, Haptics::NotPlayed);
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

fn field_beside_follower(_: &Values) -> View<Logged> {
    column((
        leaf("views follower", ViewsFollower),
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
        .style(sized(120.0, 28.0)),
    ))
    .named("root")
}

fn text_input_drained(app: &mut impl App) -> Vec<TextInputRequest> {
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

const fn field_text_input_started() -> TextInputRequest {
    TextInputRequest::Start {
        content_type: InputContentType {
            multiline: false,
            autocorrect: false,
            spellcheck: false,
            capitalize: Capitalize::None,
            return_key: ReturnKey::Done,
        },
        scroller: None,
    }
}

#[test]
fn a_leaf_that_asks_for_the_focus_on_a_text_field_and_off_it_starts_and_stops_the_host_s_text_input()
 {
    let mut app = started(field_beside_follower, Haptics::NotPlayed);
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
        vec![field_text_input_started(), TextInputRequest::RaiseKeyboard]
    );
    assert_eq!(off_field, vec![TextInputRequest::Stop]);
}

thread_local! {
    static APPLIED: std::cell::RefCell<Vec<SearchAction>> = const { std::cell::RefCell::new(Vec::new()) };
    static ASKED_ON_OPENING: std::cell::RefCell<Option<FocusRequest>> = const { std::cell::RefCell::new(None) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SearchAction {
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

fn search_field_view(_: u64, _: Reactive<u64>, _: NoProps) -> View<SearchAction> {
    text_field(
        "search field",
        "Search",
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: "Search".to_owned(),
        },
        TextFieldEvents {
            edited: |_| SearchAction::Edited,
            finished: |_| SearchAction::Finished,
        },
    )
    .style(sized(120.0, 28.0))
}

fn search_beside_follower(values: &SearchValues) -> View<SearchAction> {
    column((
        leaf("views follower", ViewsFollower),
        press_button(SearchAction::Pressed),
        button("Other")
            .named("other button")
            .style(BUTTON)
            .describe(Role::Button, "Other")
            .on_press(SearchAction::Pressed),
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
        .style(sized(120.0, 28.0)),
    ))
    .named("root")
}

fn apply_search_action(model: SearchModel, action: SearchAction) -> SearchModel {
    APPLIED.with_borrow_mut(|applied| applied.push(action));
    match action {
        SearchAction::OpenSearch => {
            if let Some(asked) = ASKED_ON_OPENING.with_borrow_mut(Option::take) {
                give_follower_a_focus_request(asked);
            }
            SearchModel { search_open: true }
        }
        SearchAction::AskForOther => {
            give_follower_a_focus_request(FocusRequest::MoveTo {
                control: ControlId::new("other button", 0),
                cause: FocusCause::App,
            });
            model
        }
        SearchAction::Pressed | SearchAction::Edited | SearchAction::Finished => model,
    }
}

const fn wake_opens_search_and_home_asks_for_the_other_button(
    _: &SearchModel,
    event: &HostEvent,
) -> Option<SearchAction> {
    match &event.kind {
        HostEventKind::Wake => Some(SearchAction::OpenSearch),
        HostEventKind::Key(KeyEvent {
            key: Key::Named(NamedKey::Home),
            ..
        }) => Some(SearchAction::AskForOther),
        _ => None,
    }
}

fn search_started() -> KitApp<SearchModel, SearchValues, SearchAction> {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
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
        root: search_beside_follower,
        apply: apply_search_action,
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
    app: &mut KitApp<SearchModel, SearchValues, SearchAction>,
    millis: u64,
    asked: Option<FocusRequest>,
) {
    if let Some(asked) = asked {
        give_follower_a_focus_request(asked);
    }
    app.handle_event(at(millis, HostEventKind::Wake));
}

#[test]
fn a_leaf_that_asks_for_the_focus_on_a_field_the_same_event_shows_gives_it_the_focus_text_input_and_the_next_key()
 {
    let mut app = search_started();
    text_input_drained(&mut app);

    open_search(&mut app, 10, Some(search_field_asked()));
    let told = last_focus_seen().focused;
    let text_input = text_input_drained(&mut app);
    key(&mut app, 20, NamedKey::Enter);

    assert_eq!(told, ControlId::new("search field", 0));
    assert_eq!(text_input.first(), Some(&field_text_input_started()));
    assert_eq!(
        APPLIED.with_borrow(Clone::clone),
        vec![SearchAction::OpenSearch, SearchAction::Finished]
    );
}

fn requests_drained(app: &mut impl App) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
}

#[test]
fn a_leaf_that_asks_for_the_focus_while_actions_are_applied_asks_for_a_frame_that_moves_it() {
    let mut app = search_started();
    requests_drained(&mut app);

    key(&mut app, 10, NamedKey::Home);
    let focused_after_key = last_focus_seen().focused;
    let requests = requests_drained(&mut app);
    app.draw_frame(frame_at(30));

    assert_eq!(
        APPLIED.with_borrow(Clone::clone),
        vec![SearchAction::AskForOther]
    );
    assert_eq!(focused_after_key, ControlId::new("root", 0));
    assert_eq!(requests, vec![HostRequest::Frame]);
    assert_eq!(last_focus_seen().focused, ControlId::new("other button", 0));
}

fn ask_in_an_event_that_shows_nothing(
    app: &mut KitApp<SearchModel, SearchValues, SearchAction>,
    millis: u64,
    asked: FocusRequest,
) {
    give_follower_a_focus_request(asked);
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(mouse(PointerPhase::Move, 290.0, 190.0)),
    ));
}

#[test]
fn a_waiting_focus_request_is_replaced_by_a_newer_one() {
    let mut app = search_started();
    ask_in_an_event_that_shows_nothing(&mut app, 10, search_field_asked());

    ask_in_an_event_that_shows_nothing(
        &mut app,
        20,
        FocusRequest::MoveTo {
            control: ControlId::new("the button", 0),
            cause: FocusCause::App,
        },
    );
    open_search(&mut app, 30, None);

    assert_eq!(last_focus_seen().focused, ControlId::new("the button", 0));
}

#[test]
fn a_waiting_focus_request_is_replaced_by_a_newer_one_taken_as_its_control_is_shown() {
    let mut app = search_started();
    ask_in_an_event_that_shows_nothing(&mut app, 10, search_field_asked());

    ASKED_ON_OPENING.with_borrow_mut(|request| {
        *request = Some(FocusRequest::MoveTo {
            control: ControlId::new("nowhere", 0),
            cause: FocusCause::App,
        });
    });
    open_search(&mut app, 20, None);

    assert_eq!(last_focus_seen().focused, ControlId::new("root", 0));
}

#[test]
fn a_waiting_focus_request_ends_with_the_next_frame_that_does_not_show_its_control() {
    let mut app = search_started();
    requests_drained(&mut app);
    ask_in_an_event_that_shows_nothing(&mut app, 10, search_field_asked());
    let requests = requests_drained(&mut app);
    app.draw_frame(frame_at(20));

    open_search(&mut app, 30, None);
    app.draw_frame(frame_at(40));

    assert_eq!(requests, vec![HostRequest::Frame]);
    assert_eq!(last_focus_seen().focused, ControlId::new("root", 0));
}
