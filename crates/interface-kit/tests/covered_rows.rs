use geometry::{Point, Size};
use host_contract::{
    App, HitKind, HostEventKind, PointerButton, PointerEvent, PointerPhase, ScrollerName,
};
use interface_kit::{ControlSizes, ListLook, ListRows, Placing, Role, Style, View, column, list};
use reactive_values::Reactive;

use crate::bar_views::{TestApp, presses_drawn};
use crate::support::mouse;
use crate::view_tree::{Action, Values, at, frame_at, pointer_at, presses, sized, started_app};

const SIZE: Size = Size::new(400.0, 200.0);

fn row_with_a_control_over_its_end(values: &Values) -> View<Action> {
    column((
        list(
            "rows",
            Reactive::new("one row", vec![1]),
            ListRows {
                key_of: |key: &u64| *key,
                props: (),
                set_up: |_, _, ()| column(()).style(sized(100.0, 20.0)),
                on_press: Some(|_| Action::Widen),
                on_menu: Some(|_, _| Action::PressedInner),
            },
            ListLook {
                scroller: ScrollerName("rows"),
                room_above: 0.0,
                room_below: 0.0,
                sizes: ControlSizes::MOUSE,
            },
        )
        .describe(Role::List, "Rows")
        .style(sized(100.0, 80.0)),
        column(())
            .style(Style {
                placing: Placing::At(Point::new(50.0, 0.0)),
                ..sized(50.0, 80.0)
            })
            .hit_kind(HitKind::Control)
            .on_press(Action::HideInner),
        presses(values),
    ))
}

fn started() -> TestApp {
    let mut app = started_app(row_with_a_control_over_its_end, SIZE, 1.0);
    app.draw_frame(frame_at(0));
    app
}

fn right_press_at(app: &mut TestApp, x: f32) {
    app.handle_event(at(
        10,
        HostEventKind::Pointer(PointerEvent {
            button: Some(PointerButton::Secondary),
            ..mouse(PointerPhase::Down, x, 15.0)
        }),
    ));
}

#[test]
fn a_right_press_on_a_control_over_a_row_opens_no_menu_of_the_row() {
    let mut app = started();
    right_press_at(&mut app, 75.0);
    assert_eq!(presses_drawn(&mut app, 20), vec![]);

    right_press_at(&mut app, 25.0);
    assert_eq!(presses_drawn(&mut app, 30), vec![Action::PressedInner]);
}

#[test]
fn a_press_on_a_control_over_a_row_is_sent_as_it_goes_down_and_not_held_by_the_row() {
    let mut app = started();
    pointer_at(&mut app, 10, PointerPhase::Down, 75.0, 15.0);
    assert_eq!(presses_drawn(&mut app, 20), vec![Action::HideInner]);
    pointer_at(&mut app, 30, PointerPhase::Up, 75.0, 15.0);
    assert_eq!(presses_drawn(&mut app, 40), vec![Action::HideInner]);
}
