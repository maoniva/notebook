use drawing::{Colour, DisplayItem, DisplayList, Layer};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    App, HostEvent, HostEventKind, Modifiers, ScrollAxis, ScrollBar, ScrollDelta, ScrollEvent,
    ScrollPhase, ScrollerName,
};
use interface_kit::{
    ControlId, ControlSizes, DescribesControls, DrawContext, KitApp, KitParts, LayerKind,
    LayersOff, Length, ListLook, ListRows, Role, ScrollViewOptions, Style, View, column, list, row,
    scroll_view,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch, set_time_limit_clock};

use crate::scrolled_views::{Drawn, drawn};
use crate::support::{NoProps, drawn_layers, fill_box};
use crate::view_tree::{at, frame_at, never_kept, rect, sized, state, stopped_clock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ShadeTheFirstRow;

struct FirstRowShade(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ShadedRow {
    key: u64,
    shade: u8,
}

#[derive(Clone, Copy)]
struct Values {
    rows: Reactive<Vec<ShadedRow>>,
}

type StretchApp = KitApp<FirstRowShade, Values, ShadeTheFirstRow>;

fn rows_of(first: &FirstRowShade) -> Vec<ShadedRow> {
    (1..=240)
        .map(|key| ShadedRow {
            key,
            shade: if key == 1 { first.0 } else { 0 },
        })
        .collect()
}

fn values(first: &FirstRowShade) -> Values {
    Values {
        rows: Reactive::new("rows", rows_of(first)),
    }
}

fn stamp(first: &FirstRowShade, values: &Values) {
    values.rows.set(rows_of(first));
}

const fn apply(mut first: FirstRowShade, _: ShadeTheFirstRow) -> FirstRowShade {
    first.0 += 1;
    first
}

const fn shade_on_a_wake(_: &FirstRowShade, event: &HostEvent) -> Option<ShadeTheFirstRow> {
    match event.kind {
        HostEventKind::Wake => Some(ShadeTheFirstRow),
        _ => None,
    }
}

fn started(root: fn(&Values) -> View<ShadeTheFirstRow>, layers_off: LayersOff) -> StretchApp {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: FirstRowShade(0),
        make_values: values,
        stamp_values: stamp,
        root,
        apply,
        other_events: shade_on_a_wake,
        keeps_last_frame: never_kept,
    })
    .with_layers_off(layers_off);
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(260.0, 300.0), 1.0)),
    ));
    app
}

fn scrolled_layer_after(app: &mut StretchApp, millis: u64, pixels: Vector) -> Layer {
    app.handle_event(at(
        millis,
        HostEventKind::Scroll(ScrollEvent {
            delta: ScrollDelta::Pixels(pixels),
            phase: ScrollPhase::Wheel,
            position: Point::new(100.0, 100.0),
            modifiers: Modifiers::NONE,
        }),
    ));
    scrolled_layer(app, millis + 5)
}

fn scrolled_layer(app: &mut StretchApp, millis: u64) -> Layer {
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

fn row_of_the_list(_: u64, row: Reactive<ShadedRow>, _: NoProps) -> View<ShadeTheFirstRow> {
    column(())
        .draw_from(row, draw_row)
        .describe(Role::ListRow, "A row of the list")
}

fn list_of_240_rows(values: &Values) -> View<ShadeTheFirstRow> {
    list(
        "rows",
        values.rows,
        ListRows {
            key_of: |row| row.key,
            props: NoProps,
            set_up: row_of_the_list,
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
fn a_list_s_covered_stretch_ends_with_its_content() {
    let mut app = started(list_of_240_rows, LayersOff::NONE);
    scrolled_layer(&mut app, 0);

    let at_the_end = scrolled_layer_after(&mut app, 10, down(100_000.0));

    assert_eq!(at_the_end.covered, rect(0.0, 13_330.0, 260.0, 600.0));
}

#[test]
fn a_list_describes_only_the_rows_any_part_of_which_shows() {
    let mut app = started(list_of_240_rows, LayersOff::NONE);
    scrolled_layer(&mut app, 0);
    let described = |app: &StretchApp| -> Vec<ControlId> {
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
        drop: 6.0,
        blur_deviation: 16.0,
        colour: Colour::opaque(0, 0, 0),
    }));
    fill_box(context, display_list);
}

fn twenty_boxes(side: Size) -> Vec<View<ShadeTheFirstRow>> {
    (0..20)
        .map(|_| {
            column(())
                .style(sized(side.width, side.height))
                .draw(draw_box_with_a_shadow)
        })
        .collect()
}

fn tall_card_in_a_scroll_view(_: &Values) -> View<ShadeTheFirstRow> {
    let boxes = twenty_boxes(Size::new(200.0, 100.0));
    column((scroll_view(
        boxes_scrolled(ScrollAxis::Vertical),
        column(boxes).style(sized(260.0, 2000.0)).draw(fill_box),
    )
    .style(sized(260.0, 200.0)),))
}

fn wide_card_in_a_scroll_view(_: &Values) -> View<ShadeTheFirstRow> {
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

#[test]
fn a_scroll_view_down_covers_one_viewport_past_each_end_of_a_card_with_a_fill_of_its_own() {
    let mut app = started(tall_card_in_a_scroll_view, LayersOff::NONE);
    let at_the_start = scrolled_layer(&mut app, 0);
    let kept = scrolled_layer_after(&mut app, 10, down(100.0));
    assert_eq!(app.drawn_again(), NOTHING);
    let moved = scrolled_layer_after(&mut app, 20, down(500.0));
    let at_the_end = scrolled_layer_after(&mut app, 30, down(5000.0));

    assert_eq!(at_the_start.covered, rect(0.0, 0.0, 260.0, 400.0));
    assert_eq!(kept, at_the_start);
    assert_eq!(moved.covered, rect(0.0, 400.0, 260.0, 600.0));
    assert_eq!(at_the_end.covered, rect(0.0, 1600.0, 260.0, 400.0));
    assert_eq!(
        [moved, at_the_end].map(|layer| layer.content_number),
        [at_the_start.content_number; 2]
    );
}

#[test]
fn a_scroll_view_sideways_covers_one_viewport_past_each_end_of_a_card_with_a_fill_of_its_own() {
    let mut app = started(wide_card_in_a_scroll_view, LayersOff::NONE);
    let at_the_start = scrolled_layer(&mut app, 0);
    let kept = scrolled_layer_after(&mut app, 10, sideways(100.0));
    assert_eq!(app.drawn_again(), NOTHING);
    let moved = scrolled_layer_after(&mut app, 20, sideways(500.0));
    let at_the_end = scrolled_layer_after(&mut app, 30, sideways(5000.0));

    assert_eq!(at_the_start.covered, rect(0.0, 0.0, 400.0, 200.0));
    assert_eq!(kept, at_the_start);
    assert_eq!(moved.covered, rect(400.0, 0.0, 600.0, 200.0));
    assert_eq!(at_the_end.covered, rect(1600.0, 0.0, 400.0, 200.0));
    assert_eq!(
        [moved, at_the_end].map(|layer| layer.content_number),
        [at_the_start.content_number; 2]
    );
}

#[test]
fn a_shadow_that_reaches_into_the_covered_stretch_is_drawn_with_its_box_outside_it() {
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
    app.draw_frame(frame_at(0));

    assert_eq!(
        app.drawn_again().last().map(String::as_str),
        Some("rows row 6")
    );
}
