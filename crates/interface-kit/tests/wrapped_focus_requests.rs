use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    App, Capitalize, HitKind, HostEventKind, HostRequest, InputContentType, NamedKey, PointerPhase,
    ReturnKey, TextInputRequest,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, FocusCause,
    FocusRequest, FocusSeen, KitApp, Leaf, Role, TextFieldEvents, TextFieldLook, TextFieldShape,
    View, button, column, leaf, text_field, wrapped,
};

use crate::view_tree::{BUTTON_STYLE, at, frame_at};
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
