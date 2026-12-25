use std::cell::Cell;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{App, EventOutcome, HostEvent, HostEventKind, PointerPhase, ScrollerName};
use interface_kit::{
    ControlId, ControlSizes, DescribesControls, DrawContext, KitApp, KitParts, ListLook, ListRows,
    OverlayOfViews, Role, RowGlide, RowReveal, View, column, list, shown_when,
};
use reactive_values::{CheckSwitch, Reactive, Readable, set_check_switch, set_time_limit_clock};

use crate::panic_message;
use crate::scrolled_views::{Drawn, drawn, wheel_lines_at};
use crate::support::{WHOLE_AREA, mouse};
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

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

const fn no_stamp(_: &RowCount, _: &Values) {}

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

fn plain_row<A: 'static>(_: u64, data: Reactive<TestRow>, _: NoProps) -> View<A> {
    column(()).draw_from(data, draw_row)
}

const LOOK: ListLook = ListLook {
    scroller: ScrollerName("rows"),
    room_above: 8.0,
    room_below: 8.0,
    sizes: ControlSizes::MOUSE,
};

fn rows_list(values: &Values) -> View<Action> {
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

fn started(count: u64, root: fn(&Values) -> View<Action>) -> KitApp<RowCount, Values, Action> {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: RowCount(count),
        make_values: rows_up_to,
        stamp_values: no_stamp,
        root,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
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
fn a_list_sets_up_and_draws_only_the_rows_that_show_or_lie_within_a_viewport_past_what_shows() {
    let mut app = started(240, rows_list);

    let frame = app.draw_frame(frame_at(0));

    let mut fills = Vec::new();
    row_fills(&frame.display_list, Point::new(0.0, 0.0), &mut fills);
    assert_eq!(
        fills,
        [
            8.0, 66.0, 124.0, 182.0, 240.0, 298.0, 356.0, 414.0, 472.0, 530.0, 588.0, 646.0
        ]
        .map(row_rect)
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
            "rows row 6",
            "rows row 7",
            "rows row 8",
            "rows row 9",
            "rows row 10",
            "rows row 11",
            "rows row 12"
        ]
    );
}

fn finger_rows_list(values: &Values) -> View<Action> {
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
        ListLook {
            sizes: ControlSizes::FINGER,
            ..LOOK
        },
    )
}

#[test]
fn a_wheel_between_two_of_a_list_s_rows_scrolls_the_list() {
    let mut app = started(240, finger_rows_list);
    app.draw_frame(frame_at(0));

    let outcome = app.handle_event(at(10, wheel_lines_at(1.0, 100.0, 75.0)));
    let frame = app.draw_frame(frame_at(15));

    let mut fills = Vec::new();
    row_fills(&frame.display_list, Point::new(0.0, 0.0), &mut fills);
    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(fills[0].origin, Point::new(12.0, -62.0));
}

#[test]
fn a_list_lays_its_rows_out_at_the_row_height_gap_and_sides_of_the_sizes_it_is_given() {
    let mut app = started(240, finger_rows_list);

    let frame = app.draw_frame(frame_at(0));

    let mut fills = Vec::new();
    row_fills(&frame.display_list, Point::new(0.0, 0.0), &mut fills);
    let finger_row = |y| Rect::new(Point::new(12.0, y), Size::new(236.0, 64.0));
    assert_eq!(
        fills,
        [
            8.0, 78.0, 148.0, 218.0, 288.0, 358.0, 428.0, 498.0, 568.0, 638.0
        ]
        .map(finger_row)
    );
}

#[test]
fn a_scroll_step_draws_nothing_until_the_viewport_nears_the_end_of_the_rows_drawn() {
    assert_eq!(
        drawn_again_per_scroll_step(240),
        vec![
            Vec::new(),
            Vec::new(),
            vec![
                "rows row 13".to_owned(),
                "rows row 14".to_owned(),
                "rows row 15".to_owned()
            ]
        ]
    );
}

#[test]
fn rows_repeated_to_24_000_draw_the_same_views_again_per_scroll_step_as_240() {
    assert_eq!(
        drawn_again_per_scroll_step(24_000),
        vec![
            Vec::new(),
            Vec::new(),
            vec![
                "rows row 13".to_owned(),
                "rows row 14".to_owned(),
                "rows row 15".to_owned()
            ]
        ]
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

fn list_keeping_a_handle(values: &Values) -> View<Action> {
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
    app.handle_event(at(10, wheel_lines_at(20.0, 100.0, 100.0)));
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeAction {
    ShowBadges,
}

pub struct BadgesShown(bool);

#[derive(Clone, Copy)]
pub struct BadgeValues {
    rows: Reactive<Vec<TestRow>>,
    badges: Reactive<bool>,
}

fn badge_values(model: &BadgesShown) -> BadgeValues {
    BadgeValues {
        rows: Reactive::new("rows", (1..=3).map(|key| TestRow { key }).collect()),
        badges: Reactive::new("badges shown", model.0),
    }
}

fn stamp_badges(model: &BadgesShown, values: &BadgeValues) {
    values.badges.set(model.0);
}

const fn show_badges(_: BadgesShown, BadgeAction::ShowBadges: BadgeAction) -> BadgesShown {
    BadgesShown(true)
}

const fn badges_on_a_pointer(_: &BadgesShown, event: &HostEvent) -> Option<BadgeAction> {
    match event.kind {
        HostEventKind::Pointer(_) => Some(BadgeAction::ShowBadges),
        _ => None,
    }
}

fn badge(_: ()) -> View<BadgeAction> {
    column(()).named("badge").describe(Role::Button, "Badge")
}

fn row_with_a_badge(_: u64, _: Reactive<TestRow>, badges: Reactive<bool>) -> View<BadgeAction> {
    column((shown_when(badges, "badge", (), badge),)).describe(Role::ListRow, "Row")
}

fn list_of_rows_with_badges(values: &BadgeValues) -> View<BadgeAction> {
    list(
        "rows",
        values.rows,
        ListRows {
            key_of: |row| row.key,
            props: values.badges,
            set_up: row_with_a_badge,
            on_press: None,
            on_menu: None,
        },
        LOOK,
    )
}

#[test]
fn a_view_shown_in_a_row_after_the_row_was_set_up_is_described_as_a_part_of_that_row() {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: BadgesShown(false),
        make_values: badge_values,
        stamp_values: stamp_badges,
        root: list_of_rows_with_badges,
        apply: show_badges,
        other_events: badges_on_a_pointer,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(260.0, 300.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));

    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Move, 250.0, 290.0)),
    ));
    app.draw_frame(frame_at(20));

    assert_eq!(
        app.control_descriptions()
            .as_slice()
            .iter()
            .filter(|description| description.label == "Badge")
            .map(|description| description.id)
            .collect::<Vec<_>>(),
        vec![
            ControlId::new("badge", 1),
            ControlId::new("badge", 2),
            ControlId::new("badge", 3)
        ]
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealAction {
    RevealRow20,
    AddRows,
}

pub struct RevealModel {
    count: u64,
    reveal: Option<RowReveal>,
}

#[derive(Clone, Copy)]
pub struct RevealValues {
    rows: Reactive<Vec<TestRow>>,
    reveal: Reactive<Option<RowReveal>>,
}

fn rows_of(model: &RevealModel) -> Vec<TestRow> {
    (1..=model.count).map(|key| TestRow { key }).collect()
}

fn reveal_values(model: &RevealModel) -> RevealValues {
    RevealValues {
        rows: Reactive::new("rows", rows_of(model)),
        reveal: Reactive::new("revealed row", model.reveal),
    }
}

fn stamp_reveal(model: &RevealModel, values: &RevealValues) {
    values.rows.set(rows_of(model));
    values.reveal.set(model.reveal);
}

const ROW_20: RowReveal = RowReveal { key: 20, asked: 1 };

const fn apply_reveal(mut model: RevealModel, action: RevealAction) -> RevealModel {
    match action {
        RevealAction::RevealRow20 => model.reveal = Some(ROW_20),
        RevealAction::AddRows => model.count = 30,
    }
    model
}

fn reveal_on_a_press(_: &RevealModel, event: &HostEvent) -> Option<RevealAction> {
    match &event.kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            Some(RevealAction::RevealRow20)
        }
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Up => {
            Some(RevealAction::AddRows)
        }
        _ => None,
    }
}

fn revealing_list(values: &RevealValues) -> View<RevealAction> {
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
    .revealed_row(values.reveal)
}

fn overlay_with_a_revealing_list(values: RevealValues) -> View<RevealAction> {
    revealing_list(&values).style(WHOLE_AREA)
}

fn page_with_a_revealing_list_in_an_overlay(values: &RevealValues) -> View<RevealAction> {
    column(()).overlay_of_views(
        values.rows.map(|rows| !rows.is_empty()),
        "overlay with a list",
        *values,
        OverlayOfViews {
            set_up: overlay_with_a_revealing_list,
            close: RevealAction::AddRows,
        },
    )
}

fn revealing_app(
    root: fn(&RevealValues) -> View<RevealAction>,
    model: RevealModel,
) -> KitApp<RevealModel, RevealValues, RevealAction> {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model,
        make_values: reveal_values,
        stamp_values: stamp_reveal,
        root,
        apply: apply_reveal,
        other_events: reveal_on_a_press,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(260.0, 300.0), 1.0)),
    ));
    app
}

fn content_layer_offset(frame: &host_contract::Frame) -> Option<Vector> {
    drawn(frame).into_iter().find_map(|drawn| match drawn {
        Drawn::Layer(offset) => Some(offset),
        _ => None,
    })
}

#[test]
fn a_row_asked_to_be_revealed_before_it_is_among_the_rows_is_revealed_once_it_is() {
    let mut app = revealing_app(
        revealing_list,
        RevealModel {
            count: 10,
            reveal: None,
        },
    );
    app.draw_frame(frame_at(0));

    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 250.0, 290.0)),
    ));
    app.draw_frame(frame_at(20));
    app.handle_event(at(
        30,
        HostEventKind::Pointer(mouse(PointerPhase::Up, 250.0, 290.0)),
    ));
    app.draw_frame(frame_at(40));
    let frame = app.draw_frame(frame_at(1_000));

    assert_eq!(content_layer_offset(&frame), Some(Vector::new(0.0, -870.0)));
}

#[test]
fn a_row_asked_to_be_revealed_when_the_app_starts_is_revealed() {
    let mut app = revealing_app(
        revealing_list,
        RevealModel {
            count: 30,
            reveal: Some(ROW_20),
        },
    );
    app.draw_frame(frame_at(0));
    app.draw_frame(frame_at(20));
    let frame = app.draw_frame(frame_at(1_000));

    assert_eq!(content_layer_offset(&frame), Some(Vector::new(0.0, -870.0)));
}

#[test]
fn a_row_asked_to_be_revealed_in_a_list_in_an_overlay_of_views_is_revealed() {
    let mut app = revealing_app(
        page_with_a_revealing_list_in_an_overlay,
        RevealModel {
            count: 30,
            reveal: Some(ROW_20),
        },
    );
    app.draw_frame(frame_at(0));
    app.draw_frame(frame_at(20));
    let frame = app.draw_frame(frame_at(1_000));

    assert_eq!(content_layer_offset(&frame), Some(Vector::new(0.0, -870.0)));
}

fn list_of_one_key(values: &Values) -> View<Action> {
    list(
        "rows",
        values.rows,
        ListRows {
            key_of: |_| 7,
            props: NoProps,
            set_up: plain_row,
            on_press: None,
            on_menu: None,
        },
        LOOK,
    )
}

#[test]
fn a_list_whose_rows_in_view_repeat_a_key_panics_naming_the_list_and_the_key() {
    let message = panic_message(|| {
        let mut app = started(240, list_of_one_key);
        app.draw_frame(frame_at(0));
    });

    assert!(
        message.contains("the list `rows` has two rows of the key 7"),
        "{message}"
    );
}

fn list_of_key_0(values: &Values) -> View<Action> {
    list(
        "rows",
        values.rows,
        ListRows {
            key_of: |_| 0,
            props: NoProps,
            set_up: plain_row,
            on_press: None,
            on_menu: None,
        },
        LOOK,
    )
}

#[test]
fn a_list_with_a_row_of_the_key_0_in_view_panics_naming_the_list() {
    let message = panic_message(|| {
        let mut app = started(240, list_of_key_0);
        app.draw_frame(frame_at(0));
    });

    assert!(
        message.contains("the list `rows` has a row of the key 0, which is the list's own part"),
        "{message}"
    );
}

pub struct RowsReversed(bool);

fn rows_in_order(model: &RowsReversed) -> Vec<TestRow> {
    let mut rows: Vec<TestRow> = (1..=3).map(|key| TestRow { key }).collect();
    if model.0 {
        rows.reverse();
    }
    rows
}

fn reversed_values(model: &RowsReversed) -> Values {
    Values {
        rows: Reactive::new("rows", rows_in_order(model)),
    }
}

fn stamp_reversed(model: &RowsReversed, values: &Values) {
    values.rows.set(rows_in_order(model));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reverse;

const fn reverse(_: RowsReversed, _: Reverse) -> RowsReversed {
    RowsReversed(true)
}

fn reverse_on_a_press(_: &RowsReversed, event: &HostEvent) -> Option<Reverse> {
    matches!(&event.kind, HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down)
        .then_some(Reverse)
}

fn reversed_list(values: &Values) -> View<Reverse> {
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

#[test]
fn rows_that_change_order_are_drawn_in_their_new_places() {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: RowsReversed(false),
        make_values: reversed_values,
        stamp_values: stamp_reversed,
        root: reversed_list,
        apply: reverse,
        other_events: reverse_on_a_press,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(260.0, 300.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));

    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 250.0, 290.0)),
    ));
    let frame = app.draw_frame(frame_at(20));

    let mut fills = Vec::new();
    row_fills(&frame.display_list, Point::new(0.0, 0.0), &mut fills);
    assert_eq!(fills.len(), 3);
}

#[derive(Clone, Copy)]
pub struct GlideValues {
    rows: Reactive<Vec<TestRow>>,
    glided: Reactive<Option<RowGlide>>,
}

pub struct GlideModel(Option<RowGlide>);

fn glide_values(model: &GlideModel) -> GlideValues {
    GlideValues {
        rows: Reactive::new("rows", (1..=3).map(|key| TestRow { key }).collect()),
        glided: Reactive::new("glided row", model.0),
    }
}

fn stamp_glide(model: &GlideModel, values: &GlideValues) {
    values.glided.set(model.0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlideRow3;

const fn glide_row_3(_: GlideModel, _: GlideRow3) -> GlideModel {
    GlideModel(Some(RowGlide {
        key: 3,
        started: host_contract::HostTime(std::time::Duration::from_millis(10)),
    }))
}

fn glide_on_a_press(_: &GlideModel, event: &HostEvent) -> Option<GlideRow3> {
    matches!(&event.kind, HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down)
        .then_some(GlideRow3)
}

fn gliding_list(values: &GlideValues) -> View<GlideRow3> {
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
    .glided_row(values.glided)
}

fn lowest_row_top(frame: &host_contract::Frame) -> f32 {
    let mut fills = Vec::new();
    row_fills(&frame.display_list, Point::new(0.0, 0.0), &mut fills);
    fills.iter().map(|fill| fill.origin.y).fold(0.0, f32::max)
}

#[test]
fn a_glided_row_rises_into_its_place_from_one_row_below_over_180_ms_easing_out() {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: GlideModel(None),
        make_values: glide_values,
        stamp_values: stamp_glide,
        root: gliding_list,
        apply: glide_row_3,
        other_events: glide_on_a_press,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(260.0, 300.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 250.0, 290.0)),
    ));

    let tops = [10, 100, 190].map(|millis| lowest_row_top(&app.draw_frame(frame_at(millis))));
    let still = app.draw_frame(frame_at(400));

    assert_eq!(tops, [182.0, 131.0, 124.0]);
    assert_eq!(lowest_row_top(&still), 124.0);
}
