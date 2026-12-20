use drawing::{DisplayItem, DisplayList};
use host_contract::{App, HostEventKind, NamedKey, PointerPhase, ScrollerName, Scrolling};
use interface_kit::{ControlSizes, ListLook, ListRows, Role, View, column, component, list};
use reactive_values::{Reactive, Readable, derived};

use crate::bar_segments::type_at;
use crate::left_out_branches::{
    BranchesApp, Change, Values, beside, fill_shade, places_of_shade, started,
};
use crate::support::{finger_event_of, key, mouse};
use crate::view_tree::{at, frame_at, sized};

fn row_with_a_mark_on_hover(_: u64, _: Reactive<u64>, values: Values) -> View<Change> {
    column((column(())
        .style(sized(10.0, 10.0))
        .draw_from(values.shade_inside, |shade, context, display_list| {
            fill_shade(*shade, context, display_list);
        })
        .shown_while_row_hovered(),))
    .style(sized(100.0, 20.0))
}

fn beside_plain_rows(values: &Values) -> View<Change> {
    beside(values, component("plain rows", *values, plain_rows))
}

fn plain_rows(values: Values) -> View<Change> {
    list(
        "rows",
        Reactive::new("two rows", vec![1, 2]),
        ListRows {
            key_of: |key| *key,
            props: values,
            set_up: row_with_a_mark_on_hover,
            on_press: None,
            on_menu: None,
        },
        ListLook {
            scroller: ScrollerName("rows"),
            room_above: 0.0,
            room_below: 0.0,
            sizes: ControlSizes::MOUSE,
        },
    )
    .describe(Role::List, "Rows")
    .style(sized(100.0, 80.0))
}

#[test]
fn a_mark_shown_while_its_row_is_hovered_shows_in_the_row_the_pointer_is_over_and_goes_as_it_leaves()
 {
    let mut app = started(beside_plain_rows, Scrolling::AppMomentum);

    type_at(&mut app, 5, "o");

    let marks = [75.0, 30.0, 75.0, 95.0].map(|down| {
        app.handle_event(at(
            10,
            HostEventKind::Pointer(mouse(PointerPhase::Move, 50.0, down)),
        ));
        (places_of_shade(&app.draw_frame(frame_at(20)), 0).iter())
            .map(|place| place.origin.y)
            .collect::<Vec<f32>>()
    });

    assert_eq!(marks, [vec![68.0], vec![10.0], vec![68.0], vec![]]);
}

fn marks_shown(app: &mut BranchesApp, millis: u64) -> Vec<f32> {
    (places_of_shade(&app.draw_frame(frame_at(millis)), 0).iter())
        .map(|place| place.origin.y)
        .collect()
}

#[test]
fn a_finger_pressed_and_lifted_over_a_row_shows_no_mark() {
    let mut app = started(beside_plain_rows, Scrolling::AppMomentum);
    type_at(&mut app, 5, "o");

    let marks = [PointerPhase::Down, PointerPhase::Up].map(|phase| {
        app.handle_event(at(
            10,
            HostEventKind::Pointer(finger_event_of(1, phase, 50.0, 75.0)),
        ));
        marks_shown(&mut app, 20)
    });

    assert_eq!(marks, [vec![], vec![]]);
}

fn plain_rows_out_of_reach_once_the_shade_outside_changes(values: &Values) -> View<Change> {
    let shade_outside = values.shade_outside;
    beside(
        values,
        component("plain rows", *values, plain_rows)
            .out_of_reach_while(derived("rows hidden", move || shade_outside.get() != 0)),
    )
}

#[test]
fn rows_put_out_of_reach_hide_the_mark_of_the_row_the_mouse_is_over() {
    let mut app = started(
        plain_rows_out_of_reach_once_the_shade_outside_changes,
        Scrolling::AppMomentum,
    );
    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Move, 50.0, 75.0)),
    ));
    let within_reach = marks_shown(&mut app, 20);

    type_at(&mut app, 30, "o");
    let out_of_reach = marks_shown(&mut app, 40);

    assert_eq!((within_reach, out_of_reach), (vec![0.0, 68.0], vec![]));
}

fn rings_among(display_list: &DisplayList) -> usize {
    (display_list.items().iter())
        .map(|item| match item {
            DisplayItem::StrokePath { .. } => 1,
            DisplayItem::Group(group) => rings_among(&group.items),
            DisplayItem::Clip { items, .. } => rings_among(items),
            _ => 0,
        })
        .sum()
}

#[test]
fn the_ring_is_drawn_on_the_undescribed_row_the_keys_are_on() {
    let mut app = started(beside_plain_rows, Scrolling::AppMomentum);
    let before = rings_among(&app.draw_frame(frame_at(10)).display_list);

    key(&mut app, 20, NamedKey::Tab);
    key(&mut app, 30, NamedKey::ArrowDown);
    let after = rings_among(&app.draw_frame(frame_at(40)).display_list);

    assert_eq!((before, after), (0, 1));
}
