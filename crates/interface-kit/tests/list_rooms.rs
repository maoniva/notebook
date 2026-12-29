use std::cell::Cell;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    App, HostEvent, HostEventKind, PointerPhase, ScrollerMotion, ScrollerName, Scrolling,
};
use interface_kit::{
    ControlSizes, DrawContext, KitApp, KitParts, ListLook, ListRooms, ListRows, View, list,
};
use reactive_values::{Reactive, Readable, set_time_limit_clock};

use crate::scrolled_views::wheel_lines_at;
use crate::support::{mouse, top_of_first_fill};
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

thread_local! {
    static KEPT_OFFSET: Cell<Option<Reactive<f64>>> = const { Cell::new(None) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomAction {
    MoreRoomAbove,
    MoreRoomBelow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomRow {
    key: u64,
}

#[derive(Debug)]
pub struct RoomModel {
    room_above: f32,
    room_below: f32,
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
        below: model.room_below,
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
        RoomAction::MoreRoomBelow => model.room_below += 50.0,
    }
    model
}

fn more_room_on_a_press(_: &RoomModel, event: &HostEvent) -> Option<RoomAction> {
    match &event.kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            Some(if pointer.position.x < 130.0 {
                RoomAction::MoreRoomAbove
            } else {
                RoomAction::MoreRoomBelow
            })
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

fn first_row_top(items: &DisplayList) -> Option<f32> {
    top_of_first_fill(items, 0.0, &|colour| colour.red == ROW_RED)
}

fn started() -> KitApp<RoomModel, RoomValues, RoomAction> {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: RoomModel {
            room_above: 8.0,
            room_below: 8.0,
        },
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
            first_row_top(&before.display_list),
            first_row_top(&after.display_list)
        ),
        (Some(8.0), Some(40.0))
    );
}

fn offsets_before_and_after_more_room_below(lines_scrolled: f32) -> (f64, f64) {
    let mut app = started();
    app.draw_frame(frame_at(0));
    app.handle_event(at(10, wheel_lines_at(lines_scrolled, 100.0, 100.0)));
    app.draw_frame(frame_at(20));
    let kept = KEPT_OFFSET.get().expect("the app made the value");
    let before = kept.get();

    app.handle_event(at(
        30,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 200.0, 5.0)),
    ));
    app.draw_frame(frame_at(40));

    (before, kept.get())
}

#[test]
fn a_list_at_its_end_moves_its_last_rows_up_by_the_room_added_below_them() {
    let (before, after) = offsets_before_and_after_more_room_below(100.0);

    assert_eq!(after - before, 50.0);
}

#[test]
fn a_list_stays_at_its_end_as_the_room_grows_step_by_step_and_the_host_rounds_each_place_down() {
    let mut app = started();
    let mut scrolling_host = state(Size::new(260.0, 300.0), 1.0);
    scrolling_host.abilities.scrolling = Scrolling::HostScroller;
    app.handle_event(at(5, HostEventKind::StateChanged(scrolling_host)));
    app.draw_frame(frame_at(5));
    app.drain_requests(&mut Vec::new());
    let kept = KEPT_OFFSET.get().expect("the app made the value");
    let settle_at = |app: &mut KitApp<_, _, _>, time, scroller_offset| {
        app.handle_event(at(
            time,
            HostEventKind::ScrollerMoved {
                scroller: ScrollerName("rows"),
                scroller_offset,
                motion: ScrollerMotion::Settled,
            },
        ));
    };
    settle_at(&mut app, 10, 100_000.0);
    app.draw_frame(frame_at(20));
    let end_before = kept.get();

    for step in 0..5 {
        app.handle_event(at(
            30 + step * 20,
            HostEventKind::Pointer(mouse(PointerPhase::Down, 200.0, 5.0)),
        ));
        app.draw_frame(frame_at(35 + step * 20));
        app.drain_requests(&mut Vec::new());
        settle_at(&mut app, 40 + step * 20, kept.get() - 0.25);
    }

    assert_eq!(kept.get() - end_before, 249.75);
}

#[test]
fn a_list_away_from_its_end_stays_where_it_is_as_room_is_added_below_its_rows() {
    assert_eq!(
        offsets_before_and_after_more_room_below(2.0),
        (116.0, 116.0)
    );
}

#[test]
fn a_list_hidden_away_from_its_end_keeps_its_place_when_it_shows_again_with_more_room_below() {
    let mut app = started();
    app.draw_frame(frame_at(0));
    app.handle_event(at(10, wheel_lines_at(2.0, 100.0, 100.0)));
    app.draw_frame(frame_at(20));
    let resized_to = |app: &mut KitApp<_, _, _>, time, height| {
        let area = state(Size::new(260.0, height), 1.0);
        app.handle_event(at(time, HostEventKind::StateChanged(area)));
    };

    resized_to(&mut app, 30, 0.0);
    app.draw_frame(frame_at(40));
    app.handle_event(at(
        50,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 200.0, 5.0)),
    ));
    resized_to(&mut app, 60, 300.0);
    app.draw_frame(frame_at(70));

    let kept = KEPT_OFFSET.get().expect("the app made the value");
    assert_eq!(kept.get(), 116.0);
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
