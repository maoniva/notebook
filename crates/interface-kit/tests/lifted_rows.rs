use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    App, HeldRow, HeldRowId, HeldRows, HostEventKind, HostRequest, HostState, PointerKind,
    PointerPhase, ScrollerName, Scrolling,
};
use interface_kit::{
    ControlSizes, KitApp, KitParts, Length, ListLook, ListRows, Placing, Style, Theme, View,
    column, list,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::{finger_event_of, showing_platform_menus};
use crate::view_tree::{at, frame_at, never_kept, sized, stopped_clock};

const APP_AREA: Size = Size::new(200.0, 300.0);
const FIRST_ROW: Rect = Rect::new(Point::new(12.0, 0.0), Size::new(176.0, 64.0));
const ROW_FILL: Colour = Colour::opaque(200, 0, 0);
const BUTTON_FILL: Colour = Colour::opaque(0, 200, 0);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sent {
    Pressed(u64),
    MenuWanted(u64, Point),
    SwappedRows,
}

#[derive(Clone, Debug, PartialEq)]
struct Model {
    rows: Vec<u64>,
    sent: Vec<Sent>,
}

type RowsApp = KitApp<Model, Reactive<Vec<u64>>, Sent>;

fn filled(colour: Colour, size: Size, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), size),
        colour,
    });
}

fn row_with_a_button(_: u64, _: Reactive<u64>, button: Size) -> View<Sent> {
    column((column(())
        .style(Style {
            placing: Placing::At(Point::new(140.0, 20.0)),
            ..sized(button.width, button.height)
        })
        .draw(|context, display_list| filled(BUTTON_FILL, context.size(), display_list)),))
    .draw(|context, display_list| filled(ROW_FILL, context.size(), display_list))
}

fn rows(values: &Reactive<Vec<u64>>) -> View<Sent> {
    list(
        "rows",
        *values,
        ListRows {
            key_of: |key: &u64| *key,
            props: Size::new(24.0, 24.0),
            set_up: row_with_a_button,
            on_press: Some(Sent::Pressed),
            on_menu: Some(Sent::MenuWanted),
        },
        ListLook {
            scroller: ScrollerName("rows"),
            room_above: 0.0,
            room_below: 0.0,
            sizes: ControlSizes::FINGER,
        },
    )
    .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        ..Style::COLUMN
    })
}

fn apply(mut model: Model, sent: Sent) -> Model {
    if sent == Sent::SwappedRows {
        model.rows.swap(0, 1);
    }
    model.sent.push(sent);
    model
}

fn lifting_held_rows() -> HostState {
    let mut state = showing_platform_menus(APP_AREA);
    state.abilities.primary_pointer = PointerKind::Finger;
    state.abilities.scrolling = Scrolling::HostScroller;
    state.abilities.held_rows = HeldRows::LiftedByPlatform;
    state
}

fn started() -> RowsApp {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            rows: vec![7, 8],
            sent: Vec::new(),
        },
        make_values: |model| Reactive::new("rows", model.rows.clone()),
        stamp_values: |model, rows| rows.set(model.rows.clone()),
        root: rows,
        apply,
        other_events: |_, event| {
            (event.kind == HostEventKind::WindowFocus(false)).then_some(Sent::SwappedRows)
        },
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(lifting_held_rows())));
    app.draw_frame(frame_at(0));
    app.keep_actions_applied();
    app
}

fn finger(app: &mut RowsApp, millis: u64, phase: PointerPhase, x: f32, y: f32) {
    let finger = finger_event_of(1, phase, x, y);
    app.handle_event(at(millis, HostEventKind::Pointer(finger)));
}

fn with_a_finger_on_the_first_row() -> RowsApp {
    let mut app = started();
    finger(&mut app, 0, PointerPhase::Down, 60.0, 30.0);
    app
}

fn lift(app: &mut RowsApp, id: HeldRowId) {
    let at_the_finger = Point::new(60.0, 30.0);
    app.handle_event(at(
        500,
        HostEventKind::HeldRowLifted {
            id,
            at: at_the_finger,
        },
    ));
}

fn with_the_first_row_lifted() -> RowsApp {
    let mut app = with_a_finger_on_the_first_row();
    let id = app.held_row().expect("a finger rests on a row").id;
    finger(&mut app, 430, PointerPhase::Cancel, 60.0, 30.0);
    lift(&mut app, id);
    app
}

fn fills(display_list: &DisplayList, from: Vector, found: &mut Vec<(Colour, Rect)>) {
    for item in display_list.items() {
        match item {
            DisplayItem::FillRect { rect, colour } => found.push((*colour, rect.moved_by(from))),
            DisplayItem::Group(group) => fills(&group.items, from.plus(group.offset), found),
            DisplayItem::Clip { items, .. } => fills(items, from, found),
            _ => {}
        }
    }
}

fn fills_of(display_list: &DisplayList) -> Vec<(Colour, Rect)> {
    let mut found = Vec::new();
    fills(display_list, Vector::new(0.0, 0.0), &mut found);
    found
}

fn rows_drawn(app: &mut RowsApp, millis: u64) -> Vec<Rect> {
    let frame = app.draw_frame(frame_at(millis));
    fills_of(&frame.display_list)
        .into_iter()
        .filter(|(colour, _)| *colour == ROW_FILL)
        .map(|(_, rect)| rect)
        .collect()
}

fn actions(app: &mut RowsApp, millis: u64) -> Vec<String> {
    app.draw_frame(frame_at(millis));
    app.actions_applied().to_vec()
}

const SECOND_ROW: Rect = Rect::new(Point::new(12.0, 70.0), Size::new(176.0, 64.0));

#[test]
fn a_row_under_a_resting_finger_is_given_whole_over_the_paper_for_the_platform_to_lift() {
    let app = with_a_finger_on_the_first_row();

    let HeldRow {
        rect,
        corner_radius,
        display_list,
        ..
    } = app.held_row().expect("a finger rests on a row");

    assert_eq!((rect, corner_radius), (FIRST_ROW, 16.0));
    assert_eq!(
        fills_of(&display_list),
        [
            (
                Theme::LIGHT.panel_fill,
                Rect::new(Point::new(0.0, 0.0), FIRST_ROW.size)
            ),
            (ROW_FILL, Rect::new(Point::new(0.0, 0.0), FIRST_ROW.size)),
            (
                BUTTON_FILL,
                Rect::new(Point::new(140.0, 20.0), Size::new(24.0, 24.0))
            ),
        ]
    );
}

#[test]
fn no_row_is_held_with_no_finger_or_once_the_finger_has_moved_or_lifted() {
    assert_eq!(started().held_row(), None);

    let mut moved = with_a_finger_on_the_first_row();
    finger(&mut moved, 100, PointerPhase::Move, 60.0, 45.0);
    assert_eq!(moved.held_row(), None);

    let mut lifted = with_a_finger_on_the_first_row();
    finger(&mut lifted, 100, PointerPhase::Up, 60.0, 30.0);
    assert_eq!(lifted.held_row(), None);
}

#[test]
fn the_app_opens_no_menu_by_itself_and_asks_for_no_wake_where_the_platform_lifts_the_row() {
    let mut app = with_a_finger_on_the_first_row();
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    assert!(
        !requests
            .iter()
            .any(|request| matches!(request, HostRequest::WakeAt(_))),
        "{requests:?}"
    );

    app.handle_event(at(900, HostEventKind::Wake));

    assert_eq!(actions(&mut app, 900), Vec::<String>::new());
}

#[test]
fn lifting_a_row_whose_touch_the_platform_took_asks_for_its_menu_at_the_finger() {
    let mut app = with_the_first_row_lifted();

    assert_eq!(
        actions(&mut app, 500),
        ["app: MenuWanted(7, Point { x: 60.0, y: 30.0 })"]
    );
}

#[test]
fn a_lifted_row_is_left_out_of_the_frames_until_it_is_back() {
    let mut app = with_the_first_row_lifted();
    assert_eq!(rows_drawn(&mut app, 510), [SECOND_ROW]);

    app.handle_event(at(900, HostEventKind::LiftedRowBack));

    assert_eq!(rows_drawn(&mut app, 910), [FIRST_ROW, SECOND_ROW]);
    assert_eq!(app.held_row(), None);
}

#[test]
fn a_lifted_row_is_given_where_it_lies_as_the_list_changes_under_it() {
    let mut app = with_a_finger_on_the_first_row();
    let id = app.held_row().expect("a finger rests on a row").id;
    lift(&mut app, id);
    app.draw_frame(frame_at(510));

    app.handle_event(at(600, HostEventKind::WindowFocus(false)));

    assert_eq!(rows_drawn(&mut app, 610), [FIRST_ROW]);
    assert_eq!(app.place_of_row(id), Some(SECOND_ROW));
    assert_eq!(app.place_of_row(HeldRowId { row: 9, ..id }), None);
}

#[test]
fn a_row_that_is_gone_as_the_platform_lifts_it_asks_for_no_menu() {
    let mut app = with_a_finger_on_the_first_row();
    let id = app.held_row().expect("a finger rests on a row").id;

    lift(&mut app, HeldRowId { row: 9, ..id });

    assert_eq!(actions(&mut app, 500), Vec::<String>::new());
    assert_eq!(rows_drawn(&mut app, 510), [FIRST_ROW, SECOND_ROW]);
}
