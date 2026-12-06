use std::cell::Cell;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{App, HostEvent, HostEventKind, ScrollerName};
use interface_kit::{DrawContext, KitApp, KitParts, ListLook, ListRows, View, column, list};
use reactive_values::{CheckSwitch, Reactive, Readable, set_check_switch, set_time_limit_clock};

use crate::panic_message;
use crate::scrolled_views::wheel_lines_at;
use crate::view_tree::{at, frame_at, state, stopped_clock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {}

#[derive(Clone, Copy)]
pub struct Values {
    rows: Reactive<Vec<TestRow>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestRow {
    key: u64,
}

pub struct RowCount(u64);

fn rows_up_to(count: &RowCount) -> Values {
    Values {
        rows: Reactive::new("rows", (1..=count.0).map(|key| TestRow { key }).collect()),
    }
}

const fn no_stamp(_: &RowCount, _: Values) {}

const fn apply(count: RowCount, _: Action) -> RowCount {
    count
}

const fn no_other_events(_: &RowCount, _: &HostEvent) -> Option<Action> {
    None
}

#[derive(Clone, Copy)]
struct NoProps;

const ROW: Colour = Colour::opaque(10, 20, 30);

fn draw_row(row: &TestRow, context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Colour::opaque(10, 20, u8::try_from(row.key % 200).unwrap_or(0)),
    });
}

fn plain_row(_: u64, data: Reactive<TestRow>, _: NoProps) -> View<Action> {
    column(()).draw_from(data, draw_row)
}

const LOOK: ListLook = ListLook {
    scroller: ScrollerName("rows"),
    room_above: 8.0,
    room_below: 8.0,
};

fn rows_list(values: Values) -> View<Action> {
    list(
        "rows",
        values.rows,
        ListRows {
            key_of: |row| row.key,
            props: NoProps,
            set_up: plain_row,
            on_press: None,
            on_menu: None,
        },
        LOOK,
    )
}

fn started(count: u64, root: fn(Values) -> View<Action>) -> KitApp<RowCount, Values, Action> {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = KitApp::new(KitParts {
        model: RowCount(count),
        make_values: rows_up_to,
        stamp_values: no_stamp,
        root,
        apply,
        other_events: no_other_events,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(260.0, 300.0), 1.0)),
    ));
    app
}

fn drawn_again_per_scroll_step(count: u64) -> Vec<Vec<String>> {
    let mut app = started(count, rows_list);
    app.draw_frame(frame_at(0));
    (1..=3)
        .map(|step| {
            app.handle_event(at(step * 10, wheel_lines_at(1.0, 100.0, 100.0)));
            app.draw_frame(frame_at(step * 10 + 5));
            app.drawn_again().to_vec()
        })
        .collect()
}

fn row_fills(items: &DisplayList, origin: Point, fills: &mut Vec<Rect>) {
    for item in items.items() {
        match item {
            DisplayItem::FillRect { rect, colour } if colour.red == ROW.red => {
                fills.push(Rect::new(
                    Point::new(origin.x + rect.origin.x, origin.y + rect.origin.y),
                    rect.size,
                ));
            }
            DisplayItem::Clip { items, .. } => row_fills(items, origin, fills),
            DisplayItem::Group(group) => row_fills(
                &group.items,
                Point::new(origin.x + group.offset.x, origin.y + group.offset.y),
                fills,
            ),
            _ => {}
        }
    }
}

const fn row_rect(y: f32) -> Rect {
    Rect::new(Point::new(8.0, y), Size::new(244.0, 52.0))
}

#[test]
fn a_list_sets_up_and_draws_only_the_rows_any_part_of_which_shows() {
    let mut app = started(240, rows_list);

    let frame = app.draw_frame(frame_at(0));

    let mut fills = Vec::new();
    row_fills(&frame.display_list, Point::new(0.0, 0.0), &mut fills);
    assert_eq!(
        fills,
        vec![
            row_rect(8.0),
            row_rect(66.0),
            row_rect(124.0),
            row_rect(182.0),
            row_rect(240.0),
            row_rect(298.0)
        ]
    );
    assert_eq!(
        app.drawn_again(),
        &[
            "rows",
            "scrolled content",
            "placed rows",
            "rows row 1",
            "rows row 2",
            "rows row 3",
            "rows row 4",
            "rows row 5",
            "rows row 6"
        ]
    );
}

#[test]
fn a_scroll_step_draws_only_the_row_coming_into_view() {
    assert_eq!(
        drawn_again_per_scroll_step(240),
        vec![
            vec!["rows row 7".to_owned()],
            vec!["rows row 8".to_owned()],
            vec!["rows row 9".to_owned()]
        ]
    );
}

#[test]
fn rows_repeated_to_24_000_draw_the_same_views_again_per_scroll_step_as_240() {
    assert_eq!(
        drawn_again_per_scroll_step(24_000),
        drawn_again_per_scroll_step(240)
    );
}

thread_local! {
    static KEPT_ROW_DATA: Cell<Option<Reactive<TestRow>>> = const { Cell::new(None) };
}

fn row_kept_past_itself(key: u64, data: Reactive<TestRow>, props: NoProps) -> View<Action> {
    if key == 1 {
        KEPT_ROW_DATA.with(|kept| kept.set(Some(data)));
    }
    plain_row(key, data, props)
}

fn list_keeping_a_handle(values: Values) -> View<Action> {
    list(
        "note list",
        values.rows,
        ListRows {
            key_of: |row| row.key,
            props: NoProps,
            set_up: row_kept_past_itself,
            on_press: None,
            on_menu: None,
        },
        LOOK,
    )
}

#[test]
fn a_row_s_handle_read_after_the_row_scrolled_away_panics_naming_the_list_and_the_row_s_key() {
    let mut app = started(240, list_keeping_a_handle);
    app.draw_frame(frame_at(0));
    app.handle_event(at(10, wheel_lines_at(2.0, 100.0, 100.0)));
    app.draw_frame(frame_at(20));
    let kept = KEPT_ROW_DATA
        .with(Cell::get)
        .expect("the first row kept its data's handle");

    let message = panic_message(|| {
        kept.get();
    });

    assert!(
        message.contains("after its scope `note list row 1` was dropped"),
        "{message}"
    );
}
