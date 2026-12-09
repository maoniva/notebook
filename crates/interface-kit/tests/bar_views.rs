use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Size};
use host_contract::{App, EventOutcome, Frame, PointerPhase};
use interface_kit::{
    Button, ControlState, DescribesControls, KitApp, Letters, Role, Row, RowItem, Theme, View, bar,
    bar_button, bar_divider, column, with_kit_fonts,
};
use text_layout::TextStyle;

use crate::view_tree::{
    Action, Model, Values, drawn_presses, frame_at, pointer_at, presses, started_app,
};

fn lettered(label: &str) -> Button {
    with_kit_fonts(|fonts| {
        let letters = Letters {
            text: label,
            style: TextStyle::PLAIN,
        };
        Button::lettered(fonts, label, letters, &Theme::LIGHT)
    })
}

fn three_buttons_and_a_divider(_: &Values) -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        vec![
            bar_button(Theme::LIGHT, lettered("B"), false).on_release(Action::PressedOuter),
            bar_button(Theme::LIGHT, lettered("I"), true).on_release(Action::PressedInner),
            bar_divider(Theme::LIGHT),
            bar_button(Theme::LIGHT, lettered("U"), false).on_release(Action::Widen),
        ],
    )
    .named("bar")
}

fn old_row() -> Row {
    let mut row = Row::of_items(
        vec![
            RowItem::Control(lettered("B")),
            RowItem::Control(lettered("I")),
            RowItem::Divider,
            RowItem::Control(lettered("U")),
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
    let mut app = started_app(three_buttons_and_a_divider, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    let mut row = old_row();
    let mouse = crate::support::mouse;

    pointer_at(&mut app, 10, PointerPhase::Down, 115.0, 60.0);
    row.handle_pointer(&mouse(PointerPhase::Down, 115.0, 60.0));
    pointer_at(&mut app, 20, PointerPhase::Move, 115.0, 150.0);
    row.handle_pointer(&mouse(PointerPhase::Move, 115.0, 150.0));
    assert_eq!(
        drawn(&app.draw_frame(frame_at(30))),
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
        ]
    );
}
