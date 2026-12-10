use drawing::{Colour, DisplayItem, DisplayList, Group};
use geometry::{Point, Rect, Scale, Size};
use host_contract::{
    App, EventOutcome, Frame, HostEventKind, NamedKey, PointerButton, PointerEvent, PointerPhase,
};
use interface_kit::{
    Button, ControlState, DescribesControls, KitApp, Letters, Role, Row, RowItem, Theme, View, bar,
    bar_button, bar_divider, column, with_kit_fonts,
};
use text_layout::TextStyle;

use crate::support::finger_event_of;
use crate::view_tree::{
    Action, Model, Values, at, drawn_presses, frame_at, pointer_at, presses, started_app, state,
};
use crate::views_among_wrapped::key;

fn lettered(label: &str) -> Button {
    with_kit_fonts(|fonts| {
        let letters = Letters {
            text: label,
            style: TextStyle::PLAIN,
        };
        Button::lettered(fonts, label, letters, &Theme::LIGHT)
    })
}

fn worded(word: &str) -> Button {
    with_kit_fonts(|fonts| Button::worded(fonts, word, &Theme::LIGHT))
}

fn three_buttons_and_a_divider(_: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        vec![
            bar_button("b button", Theme::LIGHT, lettered("B"), false, true)
                .on_release(Action::PressedOuter),
            bar_button("i button", Theme::LIGHT, lettered("I"), true, true)
                .on_release(Action::PressedInner),
            bar_divider(Theme::LIGHT),
            bar_button("u button", Theme::LIGHT, lettered("U"), false, true)
                .on_release(Action::Widen),
            bar_button("clear button", Theme::LIGHT, worded("Clear"), false, true)
                .on_release(Action::HideInner),
        ],
    )
}

fn old_row() -> Row {
    let mut row = Row::of_items(
        vec![
            RowItem::Control(lettered("B")),
            RowItem::Control(lettered("I")),
            RowItem::Divider,
            RowItem::Control(lettered("U")),
            RowItem::Control(worded("Clear")),
        ],
        Theme::LIGHT,
    );
    row.set_on(1, true);
    row.place_at(Point::new(100.0, 50.0));
    row
}

fn flattened(items: &DisplayList, into: &mut DisplayList) {
    for item in items.items() {
        match item {
            DisplayItem::Group(group) => {
                let mut inside = DisplayList::new();
                flattened(&group.items, &mut inside);
                let moved = inside.moved_by(group.offset);
                if group.opacity < u8::MAX {
                    into.push(DisplayItem::Group(Group::new(moved).faded(group.opacity)));
                } else {
                    for item in moved.items() {
                        into.push(item.clone());
                    }
                }
            }
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } => {
                let mut inside = DisplayList::new();
                flattened(items, &mut inside);
                into.push(DisplayItem::Clip {
                    rect: *rect,
                    corner_radius: *corner_radius,
                    items: inside,
                });
            }
            other => into.push(other.clone()),
        }
    }
}

fn drawn(frame: &Frame) -> DisplayList {
    let mut items = DisplayList::new();
    flattened(&frame.display_list, &mut items);
    items
}

fn drawn_by_the_old_row(row: &Row) -> DisplayList {
    let mut items = DisplayList::new();
    row.draw(&mut items);
    items
}

#[test]
fn a_bar_of_buttons_and_a_divider_draws_as_the_old_row_draws() {
    let mut app = started_app(three_buttons_and_a_divider, Size::new(400.0, 200.0), 1.0);
    let frame = app.draw_frame(frame_at(0));

    assert_eq!(drawn(&frame), drawn_by_the_old_row(&old_row()));
}

#[test]
fn a_hovered_and_a_held_button_draw_as_the_old_row_s() {
    let mut app = started_app(three_buttons_and_a_divider, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    let mut row = old_row();
    let mouse = crate::support::mouse;

    pointer_at(&mut app, 10, PointerPhase::Move, 115.0, 60.0);
    row.handle_pointer(&mouse(PointerPhase::Move, 115.0, 60.0));
    assert_eq!(
        drawn(&app.draw_frame(frame_at(20))),
        drawn_by_the_old_row(&row)
    );

    pointer_at(&mut app, 30, PointerPhase::Down, 115.0, 60.0);
    row.handle_pointer(&mouse(PointerPhase::Down, 115.0, 60.0));
    assert_eq!(
        drawn(&app.draw_frame(frame_at(40))),
        drawn_by_the_old_row(&row)
    );
}

fn bar_and_presses(values: &Values) -> View<Action> {
    column((three_buttons_and_a_divider(values), presses(values)))
}

type TestApp = KitApp<Model, Values, Action>;

fn presses_drawn(app: &mut TestApp, millis: u64) -> Vec<Action> {
    drawn_presses(&app.draw_frame(frame_at(millis)))
}

#[test]
fn a_button_sends_its_action_when_let_go_over_it_and_not_when_pressed() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    let down = pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    assert_eq!(down, EventOutcome::Handled);
    assert_eq!(presses_drawn(&mut app, 15), Vec::new());
    pointer_at(&mut app, 20, PointerPhase::Up, 116.0, 61.0);
    assert_eq!(presses_drawn(&mut app, 25), vec![Action::PressedOuter]);
}

#[test]
fn a_press_let_go_away_from_its_button_sends_nothing_and_shows_it_held_only_while_over_it() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    let mut row = old_row();
    let mouse = crate::support::mouse;

    pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    row.handle_pointer(&mouse(PointerPhase::Down, 115.0, 60.0));
    pointer_at(&mut app, 20, PointerPhase::Move, 115.0, 150.0);
    row.handle_pointer(&mouse(PointerPhase::Move, 115.0, 150.0));
    let frame = app.draw_frame(frame_at(30));
    assert_eq!(
        drawn_without_press_marks(&frame),
        drawn_by_the_old_row(&row)
    );
    pointer_at(&mut app, 40, PointerPhase::Up, 115.0, 150.0);

    assert_eq!(presses_drawn(&mut app, 50), Vec::new());
}

#[test]
fn a_press_between_buttons_is_taken_and_sends_nothing() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    let down = pointer_at(&mut app, 10, PointerPhase::Down, 104.0, 60.0);
    pointer_at(&mut app, 20, PointerPhase::Up, 104.0, 60.0);

    assert_eq!(down, EventOutcome::Handled);
    assert_eq!(presses_drawn(&mut app, 30), Vec::new());
}

#[test]
fn each_button_is_described_by_its_role_and_label_and_on_while_shown_on() {
    let mut app = started_app(three_buttons_and_a_divider, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    let described: Vec<(Role, String, bool)> = app
        .control_descriptions()
        .as_slice()
        .iter()
        .map(|control| {
            (
                control.role,
                control.label.clone(),
                control.states.contains(ControlState::On),
            )
        })
        .collect();

    assert_eq!(
        described,
        vec![
            (Role::Button, "B".to_owned(), false),
            (Role::Button, "I".to_owned(), true),
            (Role::Button, "U".to_owned(), false),
            (Role::Button, "Clear".to_owned(), false),
        ]
    );
}

fn drawn_without_press_marks(frame: &Frame) -> DisplayList {
    let mut bar_only = DisplayList::new();
    for item in drawn(frame).items() {
        if !matches!(item, DisplayItem::FillRect { rect, .. } if rect.size == Size::new(1.0, 1.0)) {
            bar_only.push(item.clone());
        }
    }
    bar_only
}

fn fills_in(frame: &Frame, colour: Colour) -> Vec<Rect> {
    fn gather(items: &DisplayList, colour: Colour, rects: &mut Vec<Rect>) {
        for item in items.items() {
            match item {
                DisplayItem::FillRoundedRect {
                    rect,
                    colour: filled,
                    ..
                } if *filled == colour => {
                    rects.push(*rect);
                }
                DisplayItem::Clip { items, .. } => gather(items, colour, rects),
                _ => {}
            }
        }
    }
    let mut rects = Vec::new();
    gather(&drawn(frame), colour, &mut rects);
    rects
}

const BOLD: Rect = Rect::new(Point::new(105.0, 55.0), Size::new(26.0, 26.0));
const ITALIC: Rect = Rect::new(Point::new(133.0, 55.0), Size::new(26.0, 26.0));

fn finger(app: &mut TestApp, millis: u64, event: PointerEvent) {
    app.handle_event(at(millis, HostEventKind::Pointer(event)));
}

#[test]
fn a_second_finger_s_press_lets_go_of_the_first_s_which_then_sends_nothing() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    finger(
        &mut app,
        10,
        finger_event_of(1, PointerPhase::Down, 118.0, 68.0),
    );
    finger(
        &mut app,
        20,
        finger_event_of(2, PointerPhase::Down, 146.0, 68.0),
    );
    let both_down = app.draw_frame(frame_at(25));
    finger(
        &mut app,
        30,
        finger_event_of(1, PointerPhase::Up, 118.0, 68.0),
    );
    finger(
        &mut app,
        40,
        finger_event_of(2, PointerPhase::Up, 146.0, 68.0),
    );
    let frame = app.draw_frame(frame_at(50));

    assert_eq!(fills_in(&both_down, Theme::LIGHT.held_fill), vec![ITALIC]);
    assert_eq!(fills_in(&frame, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(drawn_presses(&frame), vec![Action::PressedInner]);
}

#[test]
fn a_cancelled_press_sends_nothing_and_lets_go() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    pointer_at(&mut app, 20, PointerPhase::Cancel, 115.0, 60.0);
    let frame = app.draw_frame(frame_at(30));

    assert_eq!(fills_in(&frame, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(drawn_presses(&frame), Vec::new());
}

#[test]
fn a_press_whose_mouse_leaves_the_window_shows_its_button_unheld_and_still_sends_when_let_go_over_it()
 {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    pointer_at(&mut app, 20, PointerPhase::Leave, 115.0, 60.0);
    let left = app.draw_frame(frame_at(30));
    pointer_at(&mut app, 40, PointerPhase::Enter, 115.0, 60.0);
    let back = app.draw_frame(frame_at(50));
    pointer_at(&mut app, 60, PointerPhase::Up, 115.0, 60.0);

    assert_eq!(fills_in(&left, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(fills_in(&back, Theme::LIGHT.held_fill), vec![BOLD]);
    assert_eq!(presses_drawn(&mut app, 70), vec![Action::PressedOuter]);
}

#[test]
fn another_button_s_click_during_a_press_leaves_the_press_held() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    let secondary = |phase| PointerEvent {
        button: Some(PointerButton::Secondary),
        ..crate::support::mouse(phase, 115.0, 60.0)
    };

    pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    app.handle_event(at(
        20,
        HostEventKind::Pointer(secondary(PointerPhase::Down)),
    ));
    app.handle_event(at(30, HostEventKind::Pointer(secondary(PointerPhase::Up))));
    pointer_at(&mut app, 40, PointerPhase::Up, 115.0, 60.0);

    assert_eq!(presses_drawn(&mut app, 50), vec![Action::PressedOuter]);
}

#[test]
fn a_finger_s_held_press_leaves_the_mouse_hovering_another_button() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    finger(
        &mut app,
        10,
        finger_event_of(1, PointerPhase::Down, 146.0, 68.0),
    );
    pointer_at(&mut app, 20, PointerPhase::Move, 118.0, 68.0);
    let frame = app.draw_frame(frame_at(30));

    assert_eq!(fills_in(&frame, Theme::LIGHT.hovered_fill), vec![BOLD]);
    assert_eq!(fills_in(&frame, Theme::LIGHT.held_fill), vec![ITALIC]);
}

#[test]
fn tab_gives_a_button_the_focus_and_return_sends_its_action() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    key(&mut app, 10, NamedKey::Tab);
    app.draw_frame(frame_at(15));
    let focused: Vec<String> = app
        .control_descriptions()
        .as_slice()
        .iter()
        .filter(|control| control.states.contains(ControlState::Focused))
        .map(|control| control.label.clone())
        .collect();
    key(&mut app, 20, NamedKey::Enter);

    assert_eq!(focused, vec!["B".to_owned()]);
    assert_eq!(presses_drawn(&mut app, 30), vec![Action::PressedOuter]);
}

fn bar_whose_clear_button_disables_its_u_button(values: &Values) -> View<Action> {
    column((
        bar(
            Theme::LIGHT,
            Point::new(100.0, 50.0),
            u8::MAX,
            vec![
                bar_button("b button", Theme::LIGHT, lettered("B"), false, true)
                    .on_release(Action::PressedOuter),
                bar_button("i button", Theme::LIGHT, lettered("I"), true, true)
                    .on_release(Action::PressedInner),
                bar_divider(Theme::LIGHT),
                bar_button(
                    "u button",
                    Theme::LIGHT,
                    lettered("U"),
                    false,
                    values.inner_shown,
                )
                .on_release(Action::Widen),
                bar_button("clear button", Theme::LIGHT, worded("Clear"), false, true)
                    .on_release(Action::HideInner),
            ],
        ),
        presses(values),
    ))
}

fn press_clear(app: &mut TestApp, millis: u64) {
    pointer_at(app, millis, PointerPhase::Down, 210.0, 68.0);
    pointer_at(app, millis, PointerPhase::Up, 210.0, 68.0);
}

fn app_with_its_u_button_disabled() -> TestApp {
    let mut app = started_app(
        bar_whose_clear_button_disables_its_u_button,
        Size::new(400.0, 200.0),
        1.0,
    );
    app.draw_frame(frame_at(0));
    press_clear(&mut app, 5);
    assert_eq!(presses_drawn(&mut app, 6), vec![Action::HideInner]);
    app
}

#[test]
fn a_disabled_button_draws_as_the_old_row_s_and_takes_no_hover() {
    let mut app = app_with_its_u_button_disabled();
    let mut row = old_row();
    row.set_enabled(2, false);

    pointer_at(&mut app, 10, PointerPhase::Move, 183.0, 68.0);
    row.handle_pointer(&crate::support::mouse(PointerPhase::Move, 183.0, 68.0));
    let frame = app.draw_frame(frame_at(20));

    assert_eq!(
        drawn_without_press_marks(&frame),
        drawn_by_the_old_row(&row)
    );
    assert_eq!(fills_in(&frame, Theme::LIGHT.hovered_fill), Vec::new());
}

#[test]
fn a_disabled_button_takes_a_press_without_sending_it() {
    let mut app = app_with_its_u_button_disabled();

    let mouse_down = pointer_at(&mut app, 10, PointerPhase::Down, 183.0, 68.0);
    pointer_at(&mut app, 20, PointerPhase::Up, 183.0, 68.0);
    let finger_down = app.handle_event(at(
        30,
        HostEventKind::Pointer(finger_event_of(1, PointerPhase::Down, 183.0, 68.0)),
    ));
    let held = app.draw_frame(frame_at(35));
    finger(
        &mut app,
        40,
        finger_event_of(1, PointerPhase::Up, 183.0, 68.0),
    );

    assert_eq!(mouse_down, EventOutcome::Handled);
    assert_eq!(finger_down, EventOutcome::Handled);
    assert_eq!(fills_in(&held, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(presses_drawn(&mut app, 50), vec![Action::HideInner]);
}

#[test]
fn a_disabled_button_is_described_disabled_and_tab_passes_it() {
    let mut app = app_with_its_u_button_disabled();

    let disabled: Vec<String> = app
        .control_descriptions()
        .as_slice()
        .iter()
        .filter(|control| control.states.contains(ControlState::Disabled))
        .map(|control| control.label.clone())
        .collect();
    for millis in [10, 11, 12] {
        key(&mut app, millis, NamedKey::Tab);
    }

    assert_eq!(disabled, vec!["U".to_owned()]);
    assert_eq!(focused_labels(&app), vec!["Clear".to_owned()]);
}

fn focused_labels(app: &TestApp) -> Vec<String> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .filter(|control| control.states.contains(ControlState::Focused))
        .map(|control| control.label.clone())
        .collect()
}

#[test]
fn disabling_the_button_a_press_holds_lets_go_of_it_and_sends_nothing() {
    let mut app = started_app(
        bar_whose_clear_button_disables_its_u_button,
        Size::new(400.0, 200.0),
        1.0,
    );
    app.draw_frame(frame_at(0));
    for millis in [1, 2, 3, 4] {
        key(&mut app, millis, NamedKey::Tab);
    }
    assert_eq!(focused_labels(&app), vec!["Clear".to_owned()]);

    pointer_at(&mut app, 10, PointerPhase::Down, 183.0, 68.0);
    let pressed = app.draw_frame(frame_at(15));
    key(&mut app, 20, NamedKey::Enter);
    let disabled = app.draw_frame(frame_at(25));
    let moved = pointer_at(&mut app, 30, PointerPhase::Move, 184.0, 68.0);
    let still_disabled = app.draw_frame(frame_at(35));
    pointer_at(&mut app, 40, PointerPhase::Up, 184.0, 68.0);

    assert_eq!(fills_in(&pressed, Theme::LIGHT.held_fill), vec![UNDERLINE]);
    assert_eq!(fills_in(&disabled, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(moved, EventOutcome::Handled);
    assert_eq!(
        fills_in(&still_disabled, Theme::LIGHT.held_fill),
        Vec::new()
    );
    assert_eq!(presses_drawn(&mut app, 50), vec![Action::HideInner]);
}

const UNDERLINE: Rect = Rect::new(Point::new(170.0, 55.0), Size::new(26.0, 26.0));

fn pressed_by_a_finger_at(x: f32, y: f32) -> (EventOutcome, Vec<Action>) {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    let down = app.handle_event(at(
        10,
        HostEventKind::Pointer(finger_event_of(1, PointerPhase::Down, x, y)),
    ));
    finger(&mut app, 20, finger_event_of(1, PointerPhase::Up, x, y));
    (down, presses_drawn(&mut app, 30))
}

#[test]
fn a_finger_s_press_anywhere_on_the_bar_goes_to_the_nearest_button() {
    let bold = (EventOutcome::Handled, vec![Action::PressedOuter]);
    let italic = (EventOutcome::Handled, vec![Action::PressedInner]);
    let underline = (EventOutcome::Handled, vec![Action::Widen]);
    let clear = (EventOutcome::Handled, vec![Action::HideInner]);

    assert_eq!(pressed_by_a_finger_at(101.0, 51.0), bold);
    assert_eq!(pressed_by_a_finger_at(131.5, 85.0), bold);
    assert_eq!(pressed_by_a_finger_at(132.5, 85.0), italic);
    assert_eq!(pressed_by_a_finger_at(164.0, 68.0), italic);
    assert_eq!(pressed_by_a_finger_at(165.0, 68.0), underline);
    assert_eq!(pressed_by_a_finger_at(196.5, 85.0), underline);
    assert_eq!(pressed_by_a_finger_at(197.5, 85.0), clear);
    assert_eq!(pressed_by_a_finger_at(255.0, 51.0), clear);
    assert_eq!(
        pressed_by_a_finger_at(115.0, 87.0),
        (EventOutcome::Ignored, Vec::new())
    );
}

#[test]
fn a_finger_s_press_shows_its_button_held_while_it_is_the_nearest_to_the_finger_on_the_bar() {
    let mut app = started_app(bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    let mut held_after = |millis, phase, x, y| {
        finger(&mut app, millis, finger_event_of(1, phase, x, y));
        let frame = app.draw_frame(frame_at(millis));
        (
            fills_in(&frame, Theme::LIGHT.held_fill),
            drawn_presses(&frame),
        )
    };

    assert_eq!(
        held_after(10, PointerPhase::Down, 102.0, 52.0),
        (vec![BOLD], Vec::new())
    );
    assert_eq!(
        held_after(20, PointerPhase::Move, 133.0, 60.0),
        (Vec::new(), Vec::new())
    );
    assert_eq!(
        held_after(30, PointerPhase::Move, 115.0, 90.0),
        (Vec::new(), Vec::new())
    );
    assert_eq!(
        held_after(40, PointerPhase::Move, 131.5, 60.0),
        (vec![BOLD], Vec::new())
    );
    assert_eq!(
        held_after(50, PointerPhase::Up, 131.5, 60.0),
        (Vec::new(), vec![Action::PressedOuter])
    );
}

fn faded_bar(_: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        128,
        vec![
            bar_button("b button", Theme::LIGHT, lettered("B"), false, true),
            bar_button("i button", Theme::LIGHT, lettered("I"), true, true),
            bar_divider(Theme::LIGHT),
            bar_button("u button", Theme::LIGHT, lettered("U"), false, true),
            bar_button("clear button", Theme::LIGHT, worded("Clear"), false, true),
        ],
    )
}

#[test]
fn a_faded_bar_draws_as_the_old_row_drawn_faded() {
    let mut app = started_app(faded_bar, Size::new(400.0, 200.0), 1.0);
    let frame = app.draw_frame(frame_at(0));
    let mut old = DisplayList::new();
    old_row().draw_faded(128, &mut old);

    assert_eq!(drawn(&frame), old);
}

fn bar_its_button_fades(values: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        values
            .inner_shown
            .map(|shown| if *shown { u8::MAX } else { 64 }),
        vec![
            bar_button("fade button", Theme::LIGHT, lettered("F"), false, true)
                .on_release(Action::HideInner),
        ],
    )
}

fn opacities_of_faded_groups(frame: &Frame) -> Vec<u8> {
    drawn(frame)
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::Group(group) => Some(group.opacity),
            _ => None,
        })
        .collect()
}

fn bar_faded_away(values: &Values) -> View<Action> {
    column((
        bar(
            Theme::LIGHT,
            Point::new(100.0, 50.0),
            0,
            vec![
                bar_button("b button", Theme::LIGHT, lettered("B"), false, true)
                    .on_release(Action::PressedOuter),
            ],
        ),
        presses(values),
    ))
}

#[test]
fn a_button_of_a_bar_faded_to_nothing_still_sends_its_press() {
    let mut app = started_app(bar_faded_away, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    pointer_at(&mut app, 20, PointerPhase::Up, 115.0, 60.0);

    assert_eq!(presses_drawn(&mut app, 30), vec![Action::PressedOuter]);
}

#[test]
fn a_bar_s_fade_draws_no_view_again() {
    let mut app = started_app(bar_its_button_fades, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    key(&mut app, 10, NamedKey::Tab);
    let whole = app.draw_frame(frame_at(15));

    key(&mut app, 20, NamedKey::Enter);
    let faded = app.draw_frame(frame_at(25));

    assert_eq!(opacities_of_faded_groups(&whole), Vec::<u8>::new());
    assert_eq!(opacities_of_faded_groups(&faded), vec![64]);
    assert_eq!(drawn(&faded).items().len(), 1);
    assert_eq!(app.drawn_again(), &[] as &[String]);
}

fn bar_with_a_plus(_: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        vec![bar_button(
            "add button",
            Theme::LIGHT,
            Button::plus("Add"),
            false,
            true,
        )],
    )
}

fn plus_bars(display_list: &DisplayList) -> Vec<Rect> {
    display_list
        .items()
        .iter()
        .flat_map(|item| match item {
            DisplayItem::Clip { items, .. } => items.items().to_vec(),
            _ => Vec::new(),
        })
        .filter_map(|item| match item {
            DisplayItem::FillRect { rect, .. } => Some(rect),
            _ => None,
        })
        .collect()
}

#[test]
fn a_plus_on_a_button_draws_on_the_device_pixels_as_the_old_row_s_at_each_device_scale() {
    for scale in [1.0, 2.0, 3.0] {
        let mut app = started_app(bar_with_a_plus, Size::new(400.0, 200.0), scale);
        let mut row = Row::new(vec![Button::plus("Add")], Theme::LIGHT);
        row.place_at(Point::new(100.0, 50.0));
        row.set_device_scale(Scale(scale));

        let drawn = drawn(&app.draw_frame(frame_at(0)));

        let old = plus_bars(&drawn_by_the_old_row(&row));
        assert_eq!(old.len(), 3);
        for (new, old) in plus_bars(&drawn).iter().zip(&old) {
            assert!(
                (new.origin.x - old.origin.x).abs() < 0.001
                    && (new.origin.y - old.origin.y).abs() < 0.001
                    && (new.size.width - old.size.width).abs() < 0.001
                    && (new.size.height - old.size.height).abs() < 0.001,
                "{new:?} is at {old:?}, at scale {scale}"
            );
        }
        assert_eq!(plus_bars(&drawn).len(), 3);
    }
}

fn bar_with_a_plus_between_pixels(_: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.3, 50.3),
        u8::MAX,
        vec![bar_button(
            "add button",
            Theme::LIGHT,
            Button::plus("Add"),
            false,
            true,
        )],
    )
}

fn device_pixels_of_the_plus(root: fn(&Values) -> View<Action>, scale: f32) -> Vec<String> {
    let mut app = started_app(root, Size::new(400.0, 200.0), scale);
    plus_bars(&drawn(&app.draw_frame(frame_at(0))))
        .iter()
        .map(|bar| {
            format!(
                "{:.2} {:.2} {:.2} by {:.2}",
                bar.origin.x * scale,
                bar.origin.y * scale,
                bar.size.width * scale,
                bar.size.height * scale
            )
        })
        .collect()
}

#[test]
fn a_plus_on_a_button_draws_on_whole_device_pixels_at_a_fractional_scale_or_place() {
    assert_eq!(
        device_pixels_of_the_plus(bar_with_a_plus, 1.5),
        [
            "172.00 102.00 12.00 by 2.00",
            "177.00 97.00 2.00 by 5.00",
            "177.00 104.00 2.00 by 5.00"
        ]
    );
    assert_eq!(
        device_pixels_of_the_plus(bar_with_a_plus_between_pixels, 1.0),
        [
            "114.00 68.00 9.00 by 1.00",
            "118.00 64.00 1.00 by 4.00",
            "118.00 69.00 1.00 by 4.00"
        ]
    );
    assert_eq!(
        device_pixels_of_the_plus(bar_with_a_plus_between_pixels, 2.0),
        [
            "229.00 136.00 17.00 by 3.00",
            "236.00 129.00 3.00 by 7.00",
            "236.00 139.00 3.00 by 7.00"
        ]
    );
}

#[test]
fn a_plus_on_a_button_is_drawn_again_when_the_device_scale_changes() {
    let mut app = started_app(bar_with_a_plus, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    app.handle_event(at(
        10,
        HostEventKind::StateChanged(state(Size::new(400.0, 200.0), 2.0)),
    ));
    app.draw_frame(frame_at(20));

    assert_eq!(app.drawn_again(), &["add button".to_owned()]);
}
