use std::cell::{Cell, RefCell};

use drawing::{Colour, DisplayItem, DisplayList, Layer};
use geometry::{Point, Rect, Size, Vector, pixels_from_f64};
use host_contract::{
    App, HostEvent, HostEventKind, HostRequest, HostState, Modifiers, ScrollAxis, ScrollBar,
    ScrollDelta, ScrollEvent, ScrollPhase, ScrollerName,
};
use interface_kit::{
    ControlId, ControlSizes, DescribesControls, DrawContext, Ease, Easing, Goal, KitApp, KitParts,
    LayerKind, LayersOff, Length, ListLook, ListRows, Motion, Role, ScrollViewOptions, Style, View,
    animated, column, leaf, list, row, scroll_view,
};
use reactive_values::{
    CheckSwitch, Reactive, Readable, derived, set_check_switch, set_time_limit_clock,
};

use crate::own_text_input::{OneWord, OwnInputHolder};
use crate::scrolled_views::{Drawn, drawn};
use crate::support::{NoProps, drawn_layers, fill_box};
use crate::view_tree::{at, frame_at, never_kept, rect, sized, state, stopped_clock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    ShadeTheFirstRow,
    KeepTenRows,
    ShadeEveryRow,
}

#[derive(Clone, Copy)]
struct ShownRows {
    first_shade: u8,
    shade: u8,
    count: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ShadedRow {
    key: u64,
    shade: u8,
}

#[derive(Clone, Copy)]
struct Values {
    rows: Reactive<Vec<ShadedRow>>,
}

type ScrolledApp = KitApp<ShownRows, Values, Change>;

fn rows_of(shown: &ShownRows) -> Vec<ShadedRow> {
    (1..=shown.count)
        .map(|key| ShadedRow {
            key,
            shade: if key == 1 {
                shown.first_shade
            } else {
                shown.shade
            },
        })
        .collect()
}

fn values(shown: &ShownRows) -> Values {
    Values {
        rows: Reactive::new("rows", rows_of(shown)),
    }
}

fn stamp(shown: &ShownRows, values: &Values) {
    values.rows.set(rows_of(shown));
}

const fn apply(mut shown: ShownRows, change: Change) -> ShownRows {
    match change {
        Change::ShadeTheFirstRow => shown.first_shade += 100,
        Change::KeepTenRows => shown.count = 10,
        Change::ShadeEveryRow => {
            shown.first_shade += 100;
            shown.shade += 100;
        }
    }
    shown
}

const fn change_on(_: &ShownRows, event: &HostEvent) -> Option<Change> {
    match event.kind {
        HostEventKind::Wake => Some(Change::ShadeTheFirstRow),
        HostEventKind::WindowFocus(false) => Some(Change::KeepTenRows),
        HostEventKind::WindowFocus(true) => Some(Change::ShadeEveryRow),
        _ => None,
    }
}

fn started(root: fn(&Values) -> View<Change>, layers_off: LayersOff) -> ScrolledApp {
    started_on(root, layers_off, host_state())
}

fn host_state() -> HostState {
    state(Size::new(260.0, 300.0), 1.0)
}

fn started_on(
    root: fn(&Values) -> View<Change>,
    layers_off: LayersOff,
    host_state: HostState,
) -> ScrolledApp {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: ShownRows {
            first_shade: 0,
            shade: 0,
            count: 240,
        },
        make_values: values,
        stamp_values: stamp,
        root,
        apply,
        other_events: change_on,
        keeps_last_frame: never_kept,
    })
    .with_layers_off(layers_off);
    app.handle_event(at(0, HostEventKind::Started(host_state)));
    app
}

fn scrolled_layer_after(app: &mut ScrolledApp, millis: u64, pixels: Vector) -> Layer {
    scroll(app, millis, pixels);
    scrolled_layer(app, millis + 5)
}

fn scroll(app: &mut ScrolledApp, millis: u64, pixels: Vector) {
    app.handle_event(at(
        millis,
        HostEventKind::Scroll(ScrollEvent {
            delta: ScrollDelta::Pixels(pixels),
            phase: ScrollPhase::Wheel,
            position: Point::new(100.0, 100.0),
            modifiers: Modifiers::NONE,
        }),
    ));
}

fn scrolled_layer(app: &mut ScrolledApp, millis: u64) -> Layer {
    let layers = drawn_layers(&app.draw_frame(frame_at(millis)));
    assert_eq!(layers.len(), 2, "{layers:?}");
    layers[1].1
}

fn draw_row(row: &ShadedRow, context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Colour::opaque(row.shade, 0, 0),
    });
}

fn row_of_the_list(_: u64, row: Reactive<ShadedRow>, _: NoProps) -> View<Change> {
    column(())
        .draw_from(row, draw_row)
        .describe(Role::ListRow, "A row of the list")
}

fn list_of_240_rows(values: &Values) -> View<Change> {
    list_of(values, row_of_the_list)
}

fn row_60_holding_a_text_input(key: u64, row: Reactive<ShadedRow>, props: NoProps) -> View<Change> {
    if key != 60 {
        return row_of_the_list(key, row, props);
    }
    column((leaf(
        "own input holder",
        OwnInputHolder {
            holds: Cell::new(true),
            document: RefCell::new(OneWord::default()),
        },
    ),))
}

fn list_with_a_text_input_in_row_60(values: &Values) -> View<Change> {
    list_of(values, row_60_holding_a_text_input)
}

fn easing_row_of_the_list(_: u64, row: Reactive<ShadedRow>, _: NoProps) -> View<Change> {
    let goal = derived("shade goal", move || Goal {
        place: f64::from(row.get().shade),
        motion: Motion::Eased(Ease {
            millis: 100,
            easing: Easing::Linear,
        }),
    });
    let shade = animated("shade", goal, 0.1);
    column(()).draw_from(shade, |shade, context, display_list| {
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(0.0, 0.0),
                Size::new(pixels_from_f64(*shade), context.size().height),
            ),
            colour: Colour::opaque(0, 0, 0),
        });
    })
}

fn list_of_rows_that_ease(values: &Values) -> View<Change> {
    list_of(values, easing_row_of_the_list)
}

fn row_of_two_boxes(_: u64, _: Reactive<ShadedRow>, _: NoProps) -> View<Change> {
    column((
        column(()).style(sized(100.0, 26.0)).draw(fill_box),
        column(()).style(sized(100.0, 26.0)).draw(fill_box),
    ))
}

fn list_of_rows_of_two_boxes(values: &Values) -> View<Change> {
    list_of(values, row_of_two_boxes)
}

fn row_that_scrolls(_: u64, _: Reactive<ShadedRow>, _: NoProps) -> View<Change> {
    row((scroll_view(
        boxes_scrolled(ScrollAxis::Horizontal),
        row(()).style(sized(400.0, 20.0)).draw(fill_box),
    )
    .style(sized(200.0, 20.0)),))
}

fn list_of_rows_that_scroll(values: &Values) -> View<Change> {
    list_of(values, row_that_scrolls)
}

fn list_of(
    values: &Values,
    set_up: fn(u64, Reactive<ShadedRow>, NoProps) -> View<Change>,
) -> View<Change> {
    list(
        "rows",
        values.rows,
        ListRows {
            key_of: |row| row.key,
            props: NoProps,
            set_up,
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
}

const fn down(pixels: f32) -> Vector {
    Vector::new(0.0, pixels)
}

const fn sideways(pixels: f32) -> Vector {
    Vector::new(pixels, 0.0)
}

const NOTHING: &[String] = &[];

#[test]
fn a_list_covers_one_viewport_past_each_end_and_moves_that_only_within_half_a_viewport_of_its_edge()
{
    let mut app = started(list_of_240_rows, LayersOff::NONE);
    let at_the_start = scrolled_layer(&mut app, 0);
    let half_a_viewport_from_the_edge = scrolled_layer_after(&mut app, 10, down(150.0));
    assert_eq!(app.drawn_again(), NOTHING);
    let nearer = scrolled_layer_after(&mut app, 20, down(1.0));
    let far_from_both_ends = scrolled_layer_after(&mut app, 30, down(1000.0));
    let back_by_half_a_viewport = scrolled_layer_after(&mut app, 40, down(-150.0));
    assert_eq!(app.drawn_again(), NOTHING);

    assert_eq!(at_the_start.covered, rect(0.0, 0.0, 260.0, 600.0));
    assert_eq!(half_a_viewport_from_the_edge, at_the_start);
    assert_eq!(nearer.covered, rect(0.0, 0.0, 260.0, 751.0));
    assert_eq!(far_from_both_ends.covered, rect(0.0, 851.0, 260.0, 900.0));
    assert_eq!(back_by_half_a_viewport, far_from_both_ends);
    assert_eq!(
        [nearer, far_from_both_ends].map(|layer| layer.content_number),
        [at_the_start.content_number; 2]
    );
}

#[test]
fn a_row_that_changed_raises_the_content_number_which_stays_once_the_row_has_left() {
    let mut app = started(list_of_240_rows, LayersOff::NONE);
    let before = scrolled_layer(&mut app, 0).content_number;
    app.handle_event(at(10, HostEventKind::Wake));
    let shaded = scrolled_layer(&mut app, 15).content_number;
    let without_the_row = scrolled_layer_after(&mut app, 20, down(1000.0)).content_number;

    assert!(shaded > before, "{before} then {shaded}");
    assert_eq!(without_the_row, shaded);
}

#[test]
fn a_row_that_changed_while_it_was_away_raises_the_content_number_as_it_comes_back() {
    let mut app = started(list_of_240_rows, LayersOff::NONE);
    let before = scrolled_layer(&mut app, 0);
    scrolled_layer_after(&mut app, 10, down(1000.0));
    app.handle_event(at(20, HostEventKind::Wake));
    let while_away = scrolled_layer(&mut app, 25);
    let back = scrolled_layer_after(&mut app, 30, down(-1000.0));
    scrolled_layer_after(&mut app, 40, down(1000.0));
    let back_again = scrolled_layer_after(&mut app, 50, down(-1000.0));

    assert_eq!(while_away.content_number, before.content_number);
    assert_eq!(back.covered, before.covered);
    assert!(
        back.content_number > before.content_number,
        "{before:?} then {back:?}"
    );
    assert_eq!(back_again, back);
}

const SHADE_THE_FIRST_ROW: HostEventKind = HostEventKind::Wake;

fn layer_of_the_list_if_any(app: &mut ScrolledApp, millis: u64) -> Option<Layer> {
    (drawn_layers(&app.draw_frame(frame_at(millis))).get(1)).map(|(_, layer)| *layer)
}

fn content_numbers_before_and_after_the_list_was_no_layer(
    while_away: Option<HostEventKind>,
) -> [u64; 2] {
    let mut on_a_host_that_draws_the_selection = host_state();
    (on_a_host_that_draws_the_selection.abilities).draws_selection = true;
    let mut app = started_on(
        list_with_a_text_input_in_row_60,
        LayersOff::NONE,
        on_a_host_that_draws_the_selection,
    );
    let before = scrolled_layer(&mut app, 0);
    let mut times = (10..1000).step_by(10);
    let row_60_set_up = (times.by_ref())
        .find(|millis| {
            scroll(&mut app, *millis, down(200.0));
            layer_of_the_list_if_any(&mut app, millis + 5).is_none()
        })
        .expect("the list is drawn in the layer around it once row 60 is set up");
    if let Some(event) = while_away {
        app.handle_event(at(row_60_set_up + 6, event));
    }
    let first_row_back = times
        .find_map(|millis| {
            scroll(&mut app, millis, down(-200.0));
            layer_of_the_list_if_any(&mut app, millis + 5)
                .filter(|layer| layer.covered.origin == Point::new(0.0, 0.0))
        })
        .expect("the list's own layer comes back to the first row");
    assert_eq!(scrolled_layer(&mut app, 1000), first_row_back);

    [before, first_row_back].map(|layer| layer.content_number)
}

#[test]
fn a_row_that_changed_while_the_list_was_no_layer_raises_the_content_number_as_it_comes_back() {
    let [before, back] =
        content_numbers_before_and_after_the_list_was_no_layer(Some(SHADE_THE_FIRST_ROW));

    assert!(back > before, "{before} then {back}");
}

#[test]
fn a_list_that_was_no_layer_for_a_while_keeps_the_content_number_when_no_row_changed() {
    let [before, back] = content_numbers_before_and_after_the_list_was_no_layer(None);

    assert_eq!(back, before);
}

#[test]
fn rows_that_come_back_as_they_left_keep_the_content_number() {
    let mut app = started(list_of_240_rows, LayersOff::NONE);
    let before = scrolled_layer(&mut app, 0);
    for step in 1..=10 {
        scrolled_layer_after(&mut app, step * 10, down(430.0));
    }
    let mut on_the_way_back = before;
    for step in 11..=20 {
        on_the_way_back = scrolled_layer_after(&mut app, step * 10, down(-430.0));
        assert_eq!(on_the_way_back.content_number, before.content_number);
    }

    assert_eq!(on_the_way_back.covered.origin, Point::new(0.0, 0.0));
}

fn outermost_scrolled_layer(app: &mut ScrolledApp, millis: u64) -> Layer {
    drawn_layers(&app.draw_frame(frame_at(millis)))[1].1
}

fn content_numbers_there_and_back(
    root: fn(&Values) -> View<Change>,
    layer_of_the_list: fn(&mut ScrolledApp, u64) -> Layer,
) -> [u64; 2] {
    let mut app = started(root, LayersOff::NONE);
    let before = layer_of_the_list(&mut app, 0);
    let there = [down(700.0); 20];
    let and_back = [down(-700.0); 20];
    for (millis, pixels) in (10..).step_by(10).zip(there.into_iter().chain(and_back)) {
        scroll(&mut app, millis, pixels);
        layer_of_the_list(&mut app, millis + 5);
    }
    let back = layer_of_the_list(&mut app, 410);

    assert_eq!(back.covered.origin, Point::new(0.0, 0.0));
    [before, back].map(|layer| layer.content_number)
}

#[test]
fn a_whole_long_list_scrolled_through_and_back_keeps_the_content_number() {
    let [before, back] = content_numbers_there_and_back(list_of_240_rows, scrolled_layer);

    assert_eq!(back, before);
}

#[test]
fn rows_with_a_layer_of_their_own_come_back_without_raising_the_list_s_content_number() {
    let [before, back] =
        content_numbers_there_and_back(list_of_rows_that_scroll, outermost_scrolled_layer);

    assert_eq!(back, before);
}

#[test]
fn a_row_that_changed_with_a_row_in_sight_raises_the_content_number_no_second_time() {
    let mut app = started(list_of_240_rows, LayersOff::NONE);
    let before = scrolled_layer(&mut app, 0);
    scrolled_layer_after(&mut app, 10, down(1000.0));
    app.handle_event(at(20, HostEventKind::WindowFocus(true)));
    let changed = scrolled_layer(&mut app, 25);
    let back = scrolled_layer_after(&mut app, 30, down(-1000.0));

    assert!(
        changed.content_number > before.content_number,
        "{before:?} then {changed:?}"
    );
    assert_eq!(back.content_number, changed.content_number);
}

#[test]
fn a_list_s_covered_extent_ends_with_its_content() {
    let mut app = started(list_of_240_rows, LayersOff::NONE);
    scrolled_layer(&mut app, 0);

    let at_the_end = scrolled_layer_after(&mut app, 10, down(100_000.0));

    assert_eq!(at_the_end.covered, rect(0.0, 13_330.0, 260.0, 600.0));
}

#[test]
fn a_list_describes_only_the_rows_any_part_of_which_shows() {
    let mut app = started(list_of_240_rows, LayersOff::NONE);
    scrolled_layer(&mut app, 0);
    let described = |app: &ScrolledApp| -> Vec<ControlId> {
        (app.control_descriptions().as_slice().iter())
            .filter(|description| description.label == "A row of the list")
            .map(|description| description.id)
            .collect()
    };
    let at_the_start = described(&app);
    scrolled_layer_after(&mut app, 10, down(120.0));

    assert_eq!(
        at_the_start,
        (1..=6)
            .map(|key| ControlId::new("rows", key))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        described(&app),
        (3..=8)
            .map(|key| ControlId::new("rows", key))
            .collect::<Vec<_>>()
    );
}

const fn boxes_scrolled(axis: ScrollAxis) -> ScrollViewOptions {
    ScrollViewOptions {
        scroller: ScrollerName("boxes"),
        axis,
        scroll_bar: ScrollBar::Shown,
        line_length: 40.0,
    }
}

fn draw_box_with_a_shadow(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::RoundedRectShadow(drawing::RoundedRectShadow {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        corner_radius: 0.0,
        drop: f32::from(ControlSizes::MOUSE.row_shadow_drop),
        blur_deviation: f32::from(ControlSizes::MOUSE.row_shadow_blur_deviation),
        colour: Colour::opaque(0, 0, 0),
    }));
    fill_box(context, display_list);
}

fn twenty_boxes(side: Size) -> Vec<View<Change>> {
    (0..20)
        .map(|_| {
            column(())
                .style(sized(side.width, side.height))
                .draw(draw_box_with_a_shadow)
        })
        .collect()
}

fn tall_card_in_a_scroll_view(_: &Values) -> View<Change> {
    let boxes = twenty_boxes(Size::new(200.0, 100.0));
    column((scroll_view(
        boxes_scrolled(ScrollAxis::Vertical),
        column(boxes).style(sized(260.0, 2000.0)).draw(fill_box),
    )
    .style(sized(260.0, 200.0)),))
}

fn wide_card_in_a_scroll_view(_: &Values) -> View<Change> {
    let boxes = twenty_boxes(Size::new(100.0, 180.0));
    row((scroll_view(
        boxes_scrolled(ScrollAxis::Horizontal),
        row(boxes)
            .style(Style {
                width: Length::Fixed(2000.0),
                height: Length::Fixed(200.0),
                ..Style::ROW
            })
            .draw(fill_box),
    )
    .style(Style {
        width: Length::Fixed(200.0),
        height: Length::Fixed(200.0),
        ..Style::ROW
    }),))
}

fn covered_from_start_to_end(
    card: fn(&Values) -> View<Change>,
    along: fn(f32) -> Vector,
) -> [Rect; 3] {
    let mut app = started(card, LayersOff::NONE);
    let at_the_start = scrolled_layer(&mut app, 0);
    let kept = scrolled_layer_after(&mut app, 10, along(100.0));
    assert_eq!(app.drawn_again(), NOTHING);
    let moved = scrolled_layer_after(&mut app, 20, along(500.0));
    let at_the_end = scrolled_layer_after(&mut app, 30, along(5000.0));

    assert_eq!(kept, at_the_start);
    assert_eq!(
        [moved, at_the_end].map(|layer| layer.content_number),
        [at_the_start.content_number; 2]
    );
    [at_the_start, moved, at_the_end].map(|layer| layer.covered)
}

#[test]
fn a_scroll_view_down_covers_one_viewport_past_each_end_of_a_card_with_a_fill_of_its_own() {
    assert_eq!(
        covered_from_start_to_end(tall_card_in_a_scroll_view, down),
        [
            rect(0.0, 0.0, 260.0, 400.0),
            rect(0.0, 400.0, 260.0, 600.0),
            rect(0.0, 1600.0, 260.0, 400.0),
        ]
    );
}

#[test]
fn a_scroll_view_sideways_covers_one_viewport_past_each_end_of_a_card_with_a_fill_of_its_own() {
    assert_eq!(
        covered_from_start_to_end(wide_card_in_a_scroll_view, sideways),
        [
            rect(0.0, 0.0, 400.0, 200.0),
            rect(400.0, 0.0, 600.0, 200.0),
            rect(1600.0, 0.0, 400.0, 200.0),
        ]
    );
}

#[test]
fn a_shadow_that_reaches_into_the_covered_extent_is_drawn_with_its_box_outside_it() {
    let mut app = started(tall_card_in_a_scroll_view, LayersOff::NONE);
    scrolled_layer(&mut app, 0);

    let frame = app.draw_frame(frame_at(5));

    assert_eq!(
        drawn(&frame).last(),
        Some(&Drawn::Fill(rect(0.0, 400.0, 200.0, 100.0)))
    );
}

#[test]
fn a_list_whose_content_is_no_layer_draws_only_the_rows_any_part_of_which_shows() {
    let mut app = started(
        list_of_240_rows,
        LayersOff::of(&[LayerKind::ScrolledContent]),
    );
    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        drawn(&frame).last(),
        Some(&Drawn::Fill(rect(8.0, 298.0, 244.0, 52.0)))
    );
}

#[test]
fn a_row_that_shows_in_part_in_a_list_whose_content_is_no_layer_draws_only_the_view_that_shows() {
    let mut app = started(
        list_of_rows_of_two_boxes,
        LayersOff::of(&[LayerKind::ScrolledContent]),
    );
    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        drawn(&frame).last(),
        Some(&Drawn::Fill(rect(8.0, 298.0, 100.0, 26.0)))
    );
}

#[test]
fn a_scroll_view_whose_content_is_no_layer_draws_only_the_boxes_any_part_of_which_shows() {
    let mut app = started(
        tall_card_in_a_scroll_view,
        LayersOff::of(&[LayerKind::ScrolledContent]),
    );
    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        drawn(&frame).last(),
        Some(&Drawn::Fill(rect(0.0, 100.0, 200.0, 100.0)))
    );
}

#[test]
fn a_list_cut_to_fewer_rows_than_its_drawn_extent_starts_past_covers_all_that_is_left() {
    let mut app = started(list_of_240_rows, LayersOff::NONE);
    scrolled_layer(&mut app, 0);
    let far_down = scrolled_layer_after(&mut app, 10, down(5000.0));
    app.handle_event(at(20, HostEventKind::WindowFocus(false)));
    let cut = scrolled_layer(&mut app, 25);

    assert_eq!(far_down.covered, rect(0.0, 4700.0, 260.0, 900.0));
    assert_eq!(cut.covered, rect(0.0, 0.0, 260.0, 590.0));
    assert!(
        cut.content_number > far_down.content_number,
        "{far_down:?} then {cut:?}"
    );
}

fn asks_for_a_frame(app: &mut ScrolledApp) -> bool {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests.contains(&HostRequest::Frame)
}

#[test]
fn a_row_that_eases_past_the_viewport_waits_to_be_drawn_on_until_it_is_scrolled_into_sight() {
    let mut app = started(list_of_rows_that_ease, LayersOff::NONE);
    scrolled_layer(&mut app, 0);
    let past_the_viewport = scrolled_layer_after(&mut app, 10, down(120.0));
    app.handle_event(at(20, HostEventKind::Wake));
    scrolled_layer(&mut app, 20);
    asks_for_a_frame(&mut app);
    scrolled_layer(&mut app, 25);
    let asked_past_the_viewport = asks_for_a_frame(&mut app);
    let in_sight = scrolled_layer_after(&mut app, 45, down(-120.0));
    let asked_in_sight = asks_for_a_frame(&mut app);
    let frame = app.draw_frame(frame_at(70));
    let first_row_halfway = drawn(&frame).remove(1);
    let at_rest = scrolled_layer(&mut app, 200);
    asks_for_a_frame(&mut app);
    let first_row_at_rest = drawn(&app.draw_frame(frame_at(210))).remove(1);

    assert_eq!(in_sight.covered, past_the_viewport.covered);
    assert_eq!([asked_past_the_viewport, asked_in_sight], [false, true]);
    assert_eq!(first_row_halfway, Drawn::Fill(rect(8.0, 8.0, 50.0, 52.0)));
    assert_eq!(first_row_at_rest, Drawn::Fill(rect(8.0, 8.0, 100.0, 52.0)));
    assert!(
        at_rest.content_number > in_sight.content_number
            && in_sight.content_number > past_the_viewport.content_number,
        "{past_the_viewport:?} then {in_sight:?} then {at_rest:?}"
    );
    assert!(!asks_for_a_frame(&mut app));
}
