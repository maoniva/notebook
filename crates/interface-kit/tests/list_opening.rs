use std::cell::Cell;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{App, HostEvent, HostEventKind, ScrollerName};
use interface_kit::{
    ControlSizes, DrawContext, KitApp, KitParts, ListLook, ListRows, RowReveal, View, column, list,
};
use reactive_values::{Reactive, Readable, set_time_limit_clock};

use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

thread_local! {
    static KEPT_OFFSET: Cell<Option<Reactive<f64>>> = const { Cell::new(None) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoAction {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpeningRow(u8);

pub struct LeftList {
    offset: f64,
    marked: u8,
}

#[derive(Clone, Copy)]
pub struct OpeningValues {
    rows: Reactive<Vec<OpeningRow>>,
    marked: Reactive<Option<u64>>,
    revealed: Reactive<Option<RowReveal>>,
    offset: Reactive<f64>,
}

fn opening_values(left: &LeftList) -> OpeningValues {
    let offset = Reactive::new("kept offset", left.offset);
    KEPT_OFFSET.set(Some(offset));
    OpeningValues {
        rows: Reactive::new("rows", (1..=40).map(OpeningRow).collect()),
        marked: Reactive::new("marked row", Some(u64::from(left.marked))),
        revealed: Reactive::new(
            "revealed row",
            Some(RowReveal {
                key: u64::from(left.marked),
                asked: 1,
            }),
        ),
        offset,
    }
}

const fn no_stamp(_: &LeftList, _: &OpeningValues) {}

const fn apply(left: LeftList, _: NoAction) -> LeftList {
    left
}

const fn no_other_events(_: &LeftList, _: &HostEvent) -> Option<NoAction> {
    None
}

fn draw_row(row: &OpeningRow, context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Colour::opaque(row.0, 20, 30),
    });
}

fn row_in_its_own_colour(_: u64, data: Reactive<OpeningRow>, _: Size) -> View<NoAction> {
    column(()).draw_from(data, draw_row)
}

fn drawn_top_of_row(row: u8, items: &DisplayList, origin_y: f32) -> Option<f32> {
    items.items().iter().find_map(|item| match item {
        DisplayItem::FillRect { rect, colour } if *colour == Colour::opaque(row, 20, 30) => {
            Some(origin_y + rect.origin.y)
        }
        DisplayItem::Clip { items, .. } => drawn_top_of_row(row, items, origin_y),
        DisplayItem::Group(group) => drawn_top_of_row(row, &group.items, origin_y + group.offset.y),
        _ => None,
    })
}

fn list_opening_where_left(values: &OpeningValues) -> View<NoAction> {
    list(
        "rows",
        values.rows,
        ListRows {
            key_of: |row| u64::from(row.0),
            props: Size::new(0.0, 0.0),
            set_up: row_in_its_own_colour,
            on_press: None,
            on_menu: None,
        },
        ListLook {
            scroller: ScrollerName("rows"),
            room_above: 8.0,
            room_below: 8.0,
            sizes: ControlSizes::MOUSE,
        },
    )
    .offset_kept_in(values.offset)
    .opens_where_left()
    .marked_row(values.marked)
    .revealed_row(values.revealed)
}

fn offset_and_marked_row_s_top_at_first_and_through_a_reveal_s_time(
    left: LeftList,
) -> [(f64, Option<f32>); 3] {
    let marked = left.marked;
    set_time_limit_clock(stopped_clock);
    let mut app: KitApp<LeftList, OpeningValues, NoAction> =
        crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
            model: left,
            make_values: opening_values,
            stamp_values: no_stamp,
            root: list_opening_where_left,
            apply,
            other_events: no_other_events,
            keeps_last_frame: never_kept,
        });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(260.0, 300.0), 1.0)),
    ));
    let kept = KEPT_OFFSET.get().expect("the app made the value");
    [0, 90, 1_000].map(|millis| {
        let frame = app.draw_frame(frame_at(millis));
        (
            kept.get(),
            drawn_top_of_row(marked, &frame.display_list, 0.0),
        )
    })
}

#[test]
fn a_list_opens_at_the_offset_it_was_left_at_when_its_marked_row_is_in_view_there() {
    assert_eq!(
        offset_and_marked_row_s_top_at_first_and_through_a_reveal_s_time(LeftList {
            offset: 232.0,
            marked: 6,
        }),
        [(232.0, Some(66.0)); 3]
    );
}

#[test]
fn a_list_left_with_its_marked_row_out_of_view_opens_with_the_row_in_the_middle_and_eases_nothing()
{
    assert_eq!(
        offset_and_marked_row_s_top_at_first_and_through_a_reveal_s_time(LeftList {
            offset: 0.0,
            marked: 20,
        }),
        [(986.0, Some(124.0)); 3]
    );
}

#[test]
fn a_list_left_with_its_marked_row_cut_off_at_the_top_opens_with_the_row_in_the_middle() {
    assert_eq!(
        offset_and_marked_row_s_top_at_first_and_through_a_reveal_s_time(LeftList {
            offset: 300.0,
            marked: 6,
        }),
        [(174.0, Some(124.0)); 3]
    );
}
