use drawing::{DisplayItem, DisplayList};
use geometry::Point;
use host_contract::{App, HitKind, HostEventKind, NamedKey, PointerPhase, ScrollerName, Scrolling};
use interface_kit::{
    ControlSizes, ListLook, ListRows, Placing, Role, Style, View, column, component, list,
};
use reactive_values::{Reactive, Readable, derived};

use crate::bar_segments::type_at;
use crate::left_out_branches::{
    BranchesApp, Change, Values, beside, fill_shade, places_of_shade, started,
};
use crate::support::{finger_event_of, key, mouse};
use crate::view_tree::{at, frame_at, sized};

fn plain_row(_: u64, _: Reactive<u64>, _: Values) -> View<Change> {
    column(()).style(sized(100.0, 20.0))
}

fn beside_plain_rows(values: &Values) -> View<Change> {
    beside(values, component("plain rows", *values, plain_rows))
}

fn plain_rows(values: Values) -> View<Change> {
    two_rows(values, plain_row)
}

fn two_rows(
    values: Values,
    set_up: fn(u64, Reactive<u64>, Values) -> View<Change>,
) -> View<Change> {
    list(
        "rows",
        Reactive::new("two rows", vec![1, 2]),
        ListRows {
            key_of: |key| *key,
            props: values,
            set_up,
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

fn row_with_an_action(_: u64, _: Reactive<u64>, _: Values) -> View<Change> {
    column((column(())
        .style(sized(10.0, 10.0))
        .draw(|context, display_list| fill_shade(u8::from(context.held()), context, display_list))
        .hit_kind(HitKind::Control)
        .on_press(Change::Move),))
    .style(sized(100.0, 20.0))
}

fn beside_rows_with_actions(values: &Values) -> View<Change> {
    beside(
        values,
        component("rows with actions", *values, |values| {
            two_rows(values, row_with_an_action)
        }),
    )
}

#[test]
fn a_row_s_action_shows_held_until_the_mouse_that_presses_it_leaves_the_window() {
    let mut app = started(beside_rows_with_actions, Scrolling::AppMomentum);
    app.draw_frame(frame_at(5));

    let held = [
        PointerPhase::Down,
        PointerPhase::Leave,
        PointerPhase::Move,
        PointerPhase::Up,
    ]
    .map(|phase| {
        app.handle_event(at(10, HostEventKind::Pointer(mouse(phase, 12.0, 15.0))));
        places_of_shade(&app.draw_frame(frame_at(20)), 1).len()
    });

    assert_eq!(held, [1, 0, 1, 0]);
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
