use std::cell::Cell;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{App, HostEvent, HostEventKind, PointerPhase, ScrollerName};
use interface_kit::{
    ControlSizes, DrawContext, KitApp, KitParts, ListLook, ListRooms, ListRows, View, list,
};
use reactive_values::{Reactive, Readable, set_time_limit_clock};

use crate::scrolled_views::wheel_lines_at;
use crate::support::mouse;
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

thread_local! {
    static KEPT_OFFSET: Cell<Option<Reactive<f64>>> = const { Cell::new(None) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomAction {
    MoreRoomAbove,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomRow {
    key: u64,
}

#[derive(Debug)]
pub struct RoomModel {
    room_above: f32,
}

#[derive(Clone, Copy)]
pub struct RoomValues {
    rows: Reactive<Vec<RoomRow>>,
    rooms: Reactive<ListRooms>,
    offset: Reactive<f64>,
}

const fn rooms_of(model: &RoomModel) -> ListRooms {
    ListRooms {
        above: model.room_above,
        below: 8.0,
    }
}

fn room_values(model: &RoomModel) -> RoomValues {
    let offset = Reactive::new("kept offset", 0.0);
    KEPT_OFFSET.set(Some(offset));
    RoomValues {
        rows: Reactive::new("rows", (1..=40).map(|key| RoomRow { key }).collect()),
        rooms: Reactive::new("rooms", rooms_of(model)),
        offset,
    }
}

fn stamp_rooms(model: &RoomModel, values: &RoomValues) {
    values.rooms.set(rooms_of(model));
}

const fn apply_room(mut model: RoomModel, action: RoomAction) -> RoomModel {
    match action {
        RoomAction::MoreRoomAbove => model.room_above = 40.0,
    }
    model
}

fn more_room_on_a_press(_: &RoomModel, event: &HostEvent) -> Option<RoomAction> {
    match &event.kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            Some(RoomAction::MoreRoomAbove)
        }
        _ => None,
    }
}

const ROW_RED: u8 = 10;

fn draw_row(_: &RoomRow, context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Colour::opaque(ROW_RED, 20, 30),
    });
}

fn plain_row(_: u64, data: Reactive<RoomRow>, _: Size) -> View<RoomAction> {
    interface_kit::column(()).draw_from(data, draw_row)
}

fn list_with_rooms(values: &RoomValues) -> View<RoomAction> {
    list(
        "rows",
        values.rows,
        ListRows {
            key_of: |row| row.key,
            props: Size::new(0.0, 0.0),
            set_up: plain_row,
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
    .rooms_from(values.rooms)
    .offset_kept_in(values.offset)
}

fn first_row_top(items: &DisplayList, origin_y: f32) -> Option<f32> {
    items.items().iter().find_map(|item| match item {
        DisplayItem::FillRect { rect, colour } if colour.red == ROW_RED => {
            Some(origin_y + rect.origin.y)
        }
        DisplayItem::Clip { items, .. } => first_row_top(items, origin_y),
        DisplayItem::Group(group) => first_row_top(&group.items, origin_y + group.offset.y),
        _ => None,
    })
}

fn started() -> KitApp<RoomModel, RoomValues, RoomAction> {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: RoomModel { room_above: 8.0 },
        make_values: room_values,
        stamp_values: stamp_rooms,
        root: list_with_rooms,
        apply: apply_room,
        other_events: more_room_on_a_press,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(260.0, 300.0), 1.0)),
    ));
    app
}

#[test]
fn a_list_keeps_the_room_above_its_rows_that_a_property_gives_as_it_changes() {
    let mut app = started();
    let before = app.draw_frame(frame_at(0));

    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 5.0, 5.0)),
    ));
    let after = app.draw_frame(frame_at(20));

    assert_eq!(
        (
            first_row_top(&before.display_list, 0.0),
            first_row_top(&after.display_list, 0.0)
        ),
        (Some(8.0), Some(40.0))
    );
}

#[test]
fn a_list_writes_how_far_it_scrolled_to_the_value_the_app_keeps_it_in() {
    let mut app = started();
    app.draw_frame(frame_at(0));

    app.handle_event(at(10, wheel_lines_at(2.0, 100.0, 100.0)));
    app.draw_frame(frame_at(20));

    let kept = KEPT_OFFSET.get().expect("the app made the value");
    assert_eq!(kept.get(), 116.0);
}
