use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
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
    Action, Model, Values, at, drawn_presses, frame_at, pointer_at, presses, started_app,
};
use crate::views_among_wrapped::key;

pub fn lettered(label: &str) -> Button {
    with_kit_fonts(|fonts| {
        let letters = Letters {
            text: label,
            style: TextStyle::PLAIN,
        };
        Button::lettered(fonts, label, letters, &Theme::LIGHT)
    })
}

pub fn worded(word: &str) -> Button {
    with_kit_fonts(|fonts| Button::worded(fonts, word, &Theme::LIGHT))
}

pub fn four_buttons_with_a_divider_among_them() -> Vec<View<Action>> {
    vec![
        bar_button("b button", Theme::LIGHT, lettered("B"), false).on_release(Action::PressedOuter),
        bar_button("i button", Theme::LIGHT, lettered("I"), true).on_release(Action::PressedInner),
        bar_divider(Theme::LIGHT),
        bar_button("u button", Theme::LIGHT, lettered("U"), false).on_release(Action::Widen),
        bar_button("clear button", Theme::LIGHT, worded("Clear"), false)
            .on_release(Action::HideInner),
    ]
}

fn bar_of_four_buttons_and_a_divider(_: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        four_buttons_with_a_divider_among_them(),
    )
}

pub fn old_row() -> Row {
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
                for moved in inside.moved_by(group.offset).items() {
                    into.push(moved.clone());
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

pub fn drawn(frame: &Frame) -> DisplayList {
    let mut items = DisplayList::new();
    flattened(&frame.display_list, &mut items);
    items
}

pub fn drawn_by_the_old_row(row: &Row) -> DisplayList {
    let mut items = DisplayList::new();
    row.draw(&mut items);
    items
}

#[test]
fn a_bar_of_buttons_and_a_divider_draws_as_the_old_row_draws() {
    let mut app = started_app(
        bar_of_four_buttons_and_a_divider,
        Size::new(400.0, 200.0),
        1.0,
    );
    let frame = app.draw_frame(frame_at(0));

    assert_eq!(drawn(&frame), drawn_by_the_old_row(&old_row()));
}

#[test]
fn a_hovered_and_a_held_button_draw_as_the_old_row_s() {
    let mut app = started_app(
        bar_of_four_buttons_and_a_divider,
        Size::new(400.0, 200.0),
        1.0,
    );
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
    column((bar_of_four_buttons_and_a_divider(values), presses(values)))
}

pub type TestApp = KitApp<Model, Values, Action>;

pub fn presses_drawn(app: &mut TestApp, millis: u64) -> Vec<Action> {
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
    let mut app = started_app(
        bar_of_four_buttons_and_a_divider,
        Size::new(400.0, 200.0),
        1.0,
    );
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

pub fn fills_in(frame: &Frame, colour: Colour) -> Vec<Rect> {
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

pub fn finger(app: &mut TestApp, millis: u64, event: PointerEvent) {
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
