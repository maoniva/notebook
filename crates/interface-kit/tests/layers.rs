use std::cell::Cell;

use drawing::{Colour, DisplayItem, DisplayList, Group, Layer};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    App, EventOutcome, Frame, HitKind, HostEvent, HostEventKind, HostRequest, PointerPhase,
};
use interface_kit::{
    DrawContext, GroupNumbers, KitApp, KitParts, LayerKind, Leaf, Placing, Style, View, column,
    leaf, shown_when, wrapped,
};
use reactive_values::{CheckSwitch, Reactive, Readable, set_check_switch};

use crate::support::mouse;
use crate::view_tree::{at, frame_at, never_kept, rect, sized, state};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Toggle,
    Move,
    Shade,
    Nudge,
}

#[derive(Clone, Debug, PartialEq)]
struct Model {
    shown: bool,
    offset: f32,
    shade: u8,
}

#[derive(Clone, Copy)]
struct Values {
    shown: Reactive<bool>,
    offset: Reactive<f32>,
    shade: Reactive<u8>,
}

fn make_values(model: &Model) -> Values {
    Values {
        shown: Reactive::new("shown", model.shown),
        offset: Reactive::new("offset", model.offset),
        shade: Reactive::new("shade", model.shade),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.shown.set(model.shown);
    values.offset.set(model.offset);
    values.shade.set(model.shade);
}

fn apply(mut model: Model, action: Action) -> Model {
    match action {
        Action::Toggle => model.shown = !model.shown,
        Action::Move => model.offset += 30.0,
        Action::Shade => model.shade = 200,
        Action::Nudge => model.offset += 0.3,
    }
    model
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<Action> {
    None
}

fn started_app(root: fn(&Values) -> View<Action>, size: Size) -> KitApp<Model, Values, Action> {
    started_app_at_scale(root, size, 1.0)
}

fn started_app_at_scale(
    root: fn(&Values) -> View<Action>,
    size: Size,
    scale: f32,
) -> KitApp<Model, Values, Action> {
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            shown: true,
            offset: 0.0,
            shade: 100,
        },
        make_values,
        stamp_values,
        root,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(state(size, scale))));
    app
}

fn press_at(app: &mut KitApp<Model, Values, Action>, millis: u64, x: f32) {
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(mouse(PointerPhase::Down, x, 5.0)),
    ));
}

const TOGGLE_AT: f32 = 5.0;
const MOVE_AT: f32 = 15.0;
const SHADE_AT: f32 = 25.0;
const NUDGE_AT: f32 = 35.0;

const ROOT_KEY: u64 = 14_695_981_039_346_656_037;
const PANE_KEY: u64 = 4_116_863_941_369_023_524;

const fn placed_at(x: f32, y: f32, style: Style) -> Style {
    Style {
        placing: Placing::At(Point::new(x, y)),
        ..style
    }
}

fn presses() -> View<Action> {
    column((
        column(())
            .style(placed_at(0.0, 0.0, sized(10.0, 10.0)))
            .on_press(Action::Toggle),
        column(())
            .style(placed_at(10.0, 0.0, sized(10.0, 10.0)))
            .on_press(Action::Move),
        column(())
            .style(placed_at(20.0, 0.0, sized(10.0, 10.0)))
            .on_press(Action::Shade),
        column(())
            .style(placed_at(30.0, 0.0, sized(10.0, 10.0)))
            .on_press(Action::Nudge),
    ))
    .style(placed_at(0.0, 0.0, sized(40.0, 10.0)))
}

fn fill_box(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Colour::opaque(10, 20, 30),
    });
}

fn gather_layers(items: &DisplayList, layers: &mut Vec<(Vector, Layer)>) {
    for item in items.items() {
        match item {
            DisplayItem::Group(Group {
                offset,
                layer,
                items,
                ..
            }) => {
                if let Some(layer) = layer {
                    layers.push((*offset, *layer));
                }
                gather_layers(items, layers);
            }
            DisplayItem::Clip { items, .. } => gather_layers(items, layers),
            _ => {}
        }
    }
}

fn content_numbers(frame: &Frame) -> Vec<u64> {
    drawn_layers(frame)
        .into_iter()
        .map(|(_, layer)| layer.content_number)
        .collect()
}

fn drawn_layers(frame: &Frame) -> Vec<(Vector, Layer)> {
    let mut layers = Vec::new();
    gather_layers(&frame.display_list, &mut layers);
    layers
}

fn keys(frame: &Frame) -> Vec<u64> {
    drawn_layers(frame)
        .into_iter()
        .map(|(_, layer)| layer.key)
        .collect()
}

fn the_declared_layer(frame: &Frame) -> (Vector, Layer) {
    let layers = drawn_layers(frame);
    assert_eq!(layers.len(), 2, "the root's layer and the declared one");
    layers[1]
}

fn shown_layer(_: ()) -> View<Action> {
    column(())
        .style(sized(20.0, 20.0))
        .draw(fill_box)
        .layer(LayerKind::Pane)
}

fn layer_shown_when(values: &Values) -> View<Action> {
    column((
        presses(),
        shown_when(values.shown, "shown layer", (), shown_layer),
    ))
}

#[test]
fn a_layer_s_key_is_the_same_across_frames_and_when_its_view_is_made_again_in_the_same_place() {
    let mut app = started_app(layer_shown_when, Size::new(100.0, 100.0));
    let first = keys(&app.draw_frame(frame_at(0)));
    let second = keys(&app.draw_frame(frame_at(10)));
    press_at(&mut app, 20, TOGGLE_AT);
    let hidden = keys(&app.draw_frame(frame_at(30)));
    press_at(&mut app, 40, TOGGLE_AT);
    let made_again = keys(&app.draw_frame(frame_at(50)));

    assert_eq!(first, vec![ROOT_KEY, PANE_KEY]);
    assert_eq!(second, vec![ROOT_KEY, PANE_KEY]);
    assert_eq!(hidden, vec![ROOT_KEY]);
    assert_eq!(made_again, vec![ROOT_KEY, PANE_KEY]);
}

struct TwoGroupsOfOneKey;

impl interface_kit::WrappedControl for TwoGroupsOfOneKey {
    fn handle_event(&mut self, _: &HostEvent) -> Option<EventOutcome> {
        None
    }

    fn draw(&mut self, display_list: &mut DisplayList) {
        for _ in 0..2 {
            display_list.push(DisplayItem::Group(Group::new(DisplayList::new()).layered(
                Layer {
                    key: 7,
                    content_number: 1,
                    covered: rect(0.0, 0.0, 10.0, 10.0),
                },
            )));
        }
    }

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}
}

fn two_groups_of_one_key(_: &Values) -> View<Action> {
    column((wrapped("two groups of one key", TwoGroupsOfOneKey),))
}

#[test]
fn a_frame_with_two_layer_groups_of_one_key_fails() {
    let mut app = started_app(two_groups_of_one_key, Size::new(100.0, 100.0));

    let message = crate::panic_message(|| {
        app.draw_frame(frame_at(0));
    });

    assert_eq!(message, "two layer groups of the frame have the key 7");
}

thread_local! {
    static WRAPPED_SHADE: Cell<u8> = const { Cell::new(10) };
}

struct ShadedWrapped;

impl interface_kit::WrappedControl for ShadedWrapped {
    fn handle_event(&mut self, _: &HostEvent) -> Option<EventOutcome> {
        None
    }

    fn draw(&mut self, display_list: &mut DisplayList) {
        display_list.push(DisplayItem::FillRect {
            rect: rect(0.0, 0.0, 10.0, 10.0),
            colour: Colour::opaque(WRAPPED_SHADE.get(), 0, 0),
        });
    }

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}
}

fn shaded_wrapped(_: &Values) -> View<Action> {
    column((wrapped("shaded wrapped", ShadedWrapped),))
}

#[test]
fn a_layer_holding_a_wrapped_control_raises_its_content_number_only_when_the_control_draws_other_items()
 {
    WRAPPED_SHADE.set(10);
    let mut app = started_app(shaded_wrapped, Size::new(100.0, 100.0));
    let first = content_numbers(&app.draw_frame(frame_at(0)));
    let same = content_numbers(&app.draw_frame(frame_at(10)));
    WRAPPED_SHADE.set(20);
    let shaded = content_numbers(&app.draw_frame(frame_at(20)));
    let shaded_again = content_numbers(&app.draw_frame(frame_at(30)));

    assert_eq!(
        (first, same, shaded, shaded_again),
        (vec![3], vec![3], vec![4], vec![4])
    );
}

fn wrapped_in_a_moved_layer(values: &Values) -> View<Action> {
    column((
        presses(),
        column((wrapped("shaded wrapped", ShadedWrapped).style(sized(20.0, 20.0)),))
            .style(placed_at(20.0, 20.0, sized(40.0, 40.0)))
            .layer(LayerKind::Pane)
            .group_numbers_from(values.offset, |offset| GroupNumbers {
                offset: Vector::new(*offset, 0.0),
                ..GroupNumbers::NONE
            }),
    ))
}

#[test]
fn a_layer_whose_wrapped_control_leaves_sight_never_lowers_its_content_number() {
    WRAPPED_SHADE.set(10);
    let mut app = started_app(wrapped_in_a_moved_layer, Size::new(100.0, 100.0));
    let mut numbers = vec![
        the_declared_layer(&app.draw_frame(frame_at(0)))
            .1
            .content_number,
    ];
    for (millis, shade) in [(10, 20), (20, 30)] {
        WRAPPED_SHADE.set(shade);
        numbers.push(
            the_declared_layer(&app.draw_frame(frame_at(millis)))
                .1
                .content_number,
        );
    }
    for millis in [30, 50, 70, 90] {
        press_at(&mut app, millis, MOVE_AT);
        numbers.push(
            the_declared_layer(&app.draw_frame(frame_at(millis + 10)))
                .1
                .content_number,
        );
    }
    assert_eq!(numbers, vec![9, 10, 11, 11, 11, 12, 12]);
}

fn moved_layer(values: &Values) -> View<Action> {
    column((
        presses(),
        column((column(()).style(sized(20.0, 20.0)).draw(fill_box),))
            .style(placed_at(20.0, 20.0, sized(40.0, 40.0)))
            .layer(LayerKind::Pane)
            .group_numbers_from(values.offset, |offset| GroupNumbers {
                offset: Vector::new(*offset, 0.0),
                ..GroupNumbers::NONE
            }),
    ))
}

#[test]
fn a_moved_layer_keeps_its_content_number_and_draws_nothing_again() {
    let mut app = started_app(moved_layer, Size::new(200.0, 100.0));
    let (before_offset, before) = the_declared_layer(&app.draw_frame(frame_at(0)));
    press_at(&mut app, 10, MOVE_AT);
    let (after_offset, after) = the_declared_layer(&app.draw_frame(frame_at(20)));

    assert_eq!(before_offset, Vector::new(20.0, 20.0));
    assert_eq!(after_offset, Vector::new(50.0, 20.0));
    assert_eq!((before.content_number, after.content_number), (9, 9));
    assert_eq!(app.drawn_again(), &[] as &[String]);
}

fn shaded_layer(values: &Values) -> View<Action> {
    column((
        presses(),
        column((column(())
            .style(sized(20.0, 20.0))
            .fill_from(values.shade, |shade, _| Some(Colour::opaque(*shade, 0, 0))),))
        .style(placed_at(20.0, 20.0, sized(40.0, 40.0)))
        .layer(LayerKind::Pane),
    ))
}

#[test]
fn a_changed_value_read_inside_a_layer_raises_its_content_number() {
    let mut app = started_app(shaded_layer, Size::new(100.0, 100.0));
    let (_, before) = the_declared_layer(&app.draw_frame(frame_at(0)));
    let (_, unchanged) = the_declared_layer(&app.draw_frame(frame_at(10)));
    press_at(&mut app, 20, SHADE_AT);
    let (_, after) = the_declared_layer(&app.draw_frame(frame_at(30)));

    assert_eq!(
        (
            before.content_number,
            unchanged.content_number,
            after.content_number
        ),
        (9, 9, 15)
    );
}

thread_local! {
    static PLANTED_SHADE: Cell<u8> = const { Cell::new(0) };
}

struct UntrackedShade;

impl Leaf<Action> for UntrackedShade {
    fn measure(&self) -> Size {
        Size::new(10.0, 10.0)
    }

    fn draw(&self, _: &DrawContext, display_list: &mut DisplayList) {
        display_list.push(DisplayItem::FillRect {
            rect: rect(0.0, 0.0, 10.0, 10.0),
            colour: Colour::opaque(PLANTED_SHADE.get(), 0, 0),
        });
    }
}

fn planted_fault(_: &Values) -> View<Action> {
    column((
        presses(),
        column((leaf("untracked shade", UntrackedShade),))
            .named("planted layer")
            .style(placed_at(20.0, 20.0, sized(40.0, 40.0)))
            .layer(LayerKind::Pane),
    ))
}

#[test]
fn a_view_that_changes_its_items_without_a_changed_read_fails_the_item_check_naming_it() {
    let mut app = started_app(planted_fault, Size::new(100.0, 100.0));
    app.draw_frame(frame_at(0));
    PLANTED_SHADE.set(90);

    let message = crate::panic_message(|| {
        app.draw_frame(frame_at(10));
    });

    assert_eq!(
        message,
        "the view `untracked shade` drew other items, or moved, in the layer `planted layer`, whose content number did \
         not change: a read went untracked"
    );
}

fn tall_layer(_: &Values) -> View<Action> {
    column((
        presses(),
        column((
            column(()).style(sized(100.0, 100.0)).draw(fill_box),
            column(()).style(sized(100.0, 100.0)).draw(fill_box),
            column(()).style(sized(100.0, 100.0)).draw(fill_box),
        ))
        .style(placed_at(0.0, 20.0, sized(100.0, 300.0)))
        .layer(LayerKind::ScrolledContent),
    ))
}

#[test]
fn a_layer_that_shows_more_of_the_same_content_keeps_its_content_number_while_its_covered_rectangle_grows()
 {
    let mut app = started_app(tall_layer, Size::new(100.0, 150.0));
    let (_, before) = the_declared_layer(&app.draw_frame(frame_at(0)));
    app.handle_event(at(
        10,
        HostEventKind::StateChanged(state(Size::new(100.0, 400.0), 1.0)),
    ));
    let (_, after) = the_declared_layer(&app.draw_frame(frame_at(20)));

    assert_eq!(before.covered, rect(0.0, 0.0, 100.0, 200.0));
    assert_eq!(after.covered, rect(0.0, 0.0, 100.0, 300.0));
    assert_eq!((before.content_number, after.content_number), (11, 11));
}

fn one_box(_: &Values) -> View<Action> {
    column((column(())
        .style(placed_at(5.0, 5.0, sized(10.0, 10.0)))
        .draw(fill_box),))
}

#[test]
fn the_kit_s_app_declares_the_root_as_a_layer_covering_what_its_views_draw() {
    let mut app = started_app(one_box, Size::new(100.0, 150.0));
    let frame = app.draw_frame(frame_at(0));

    let layers = drawn_layers(&frame);
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].0, Vector::new(0.0, 0.0));
    assert_eq!(layers[0].1.covered, rect(5.0, 5.0, 10.0, 10.0));
}

fn layer_with_a_view_shown_when(values: &Values) -> View<Action> {
    column((
        presses(),
        column(())
            .style(placed_at(50.0, 0.0, sized(10.0, 10.0)))
            .fill_from(values.shade, |shade, _| Some(Colour::opaque(*shade, 0, 0))),
        column((shown_when(values.shown, "shown box", (), shown_box),)).style(placed_at(
            0.0,
            20.0,
            sized(40.0, 40.0),
        )),
    ))
}

fn shown_box(_: ()) -> View<Action> {
    column(())
        .style(placed_at(0.0, 0.0, sized(20.0, 20.0)))
        .draw(fill_box)
}

#[test]
fn a_view_that_goes_when_its_value_turns_false_raises_its_layer_s_content_number() {
    let mut app = started_app(layer_with_a_view_shown_when, Size::new(100.0, 100.0));
    let mounted = content_numbers(&app.draw_frame(frame_at(0)));
    press_at(&mut app, 10, SHADE_AT);
    let shaded = content_numbers(&app.draw_frame(frame_at(20)));
    press_at(&mut app, 30, TOGGLE_AT);
    let gone = content_numbers(&app.draw_frame(frame_at(40)));
    press_at(&mut app, 50, TOGGLE_AT);
    let back = content_numbers(&app.draw_frame(frame_at(60)));

    assert_eq!(
        (mounted, shaded, gone, back),
        (vec![11], vec![16], vec![21], vec![25])
    );
}

fn nudged_layer(values: &Values) -> View<Action> {
    column((
        presses(),
        column((column(())
            .style(placed_at(12.5, 0.0, sized(10.0, 10.0)))
            .draw(fill_box),))
        .style(placed_at(20.0, 20.0, sized(40.0, 40.0)))
        .layer(LayerKind::Pane)
        .group_numbers_from(values.offset, |offset| GroupNumbers {
            offset: Vector::new(*offset, 0.0),
            ..GroupNumbers::NONE
        }),
    ))
}

fn drawn_boxes(frame: &Frame) -> Vec<Rect> {
    crate::view_tree::drawn_fills(frame)
        .into_iter()
        .map(|(_, rect)| rect)
        .collect()
}

#[test]
fn a_layer_moved_by_parts_of_a_pixel_keeps_each_view_s_place_in_it_and_its_content_number() {
    let mut app = started_app(nudged_layer, Size::new(100.0, 100.0));
    let at_rest = app.draw_frame(frame_at(0));
    press_at(&mut app, 10, NUDGE_AT);
    let nudged_once = app.draw_frame(frame_at(20));
    press_at(&mut app, 30, NUDGE_AT);
    let nudged_twice = app.draw_frame(frame_at(40));

    assert_eq!(
        [&at_rest, &nudged_once, &nudged_twice].map(drawn_boxes),
        [
            vec![rect(33.0, 20.0, 10.0, 10.0)],
            vec![rect(33.0, 20.0, 10.0, 10.0)],
            vec![rect(34.0, 20.0, 10.0, 10.0)],
        ]
    );
    assert_eq!(
        [&at_rest, &nudged_once, &nudged_twice]
            .map(|frame| the_declared_layer(frame).1.content_number),
        [9, 9, 9]
    );
}

#[test]
fn a_layer_moved_at_a_scale_of_one_and_a_half_keeps_its_content_number() {
    let mut app = started_app_at_scale(nudged_layer, Size::new(100.0, 100.0), 1.5);
    let before = app.draw_frame(frame_at(0));
    press_at(&mut app, 10, MOVE_AT);
    let after = app.draw_frame(frame_at(20));

    assert_eq!(
        [&before, &after].map(|frame| the_declared_layer(frame).1.content_number),
        [10, 10]
    );
}

#[test]
fn a_layer_moved_by_part_of_a_pixel_at_a_scale_of_three_keeps_its_content_number() {
    let mut app = started_app_at_scale(nudged_layer, Size::new(100.0, 100.0), 3.0);
    let before = app.draw_frame(frame_at(0));
    press_at(&mut app, 10, NUDGE_AT);
    let after = app.draw_frame(frame_at(20));

    assert_eq!(
        [&before, &after].map(|frame| the_declared_layer(frame).1.content_number),
        [10, 10]
    );
}

#[test]
fn a_change_of_scale_raises_every_layer_s_content_number() {
    let mut app = started_app(nudged_layer, Size::new(100.0, 100.0));
    let before = content_numbers(&app.draw_frame(frame_at(0)));
    app.handle_event(at(
        10,
        HostEventKind::StateChanged(state(Size::new(100.0, 100.0), 2.0)),
    ));
    let after = content_numbers(&app.draw_frame(frame_at(20)));

    assert_eq!((before, after), (vec![8, 9], vec![11, 11]));
}

struct HeightFromShade {
    shade: Reactive<u8>,
}

impl Leaf<Action> for HeightFromShade {
    fn measure(&self) -> Size {
        Size::new(10.0, f32::from(self.shade.get()) / 10.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}
}

fn growing_inner_layer(values: &Values) -> View<Action> {
    column((
        presses(),
        column((
            column((leaf(
                "growing",
                HeightFromShade {
                    shade: values.shade,
                },
            ),))
            .named("inner layer")
            .layer(LayerKind::ScrolledContent),
            column(())
                .style(sized(10.0, 10.0))
                .draw(fill_box)
                .named("below"),
        ))
        .named("outer layer")
        .style(placed_at(0.0, 20.0, sized(40.0, 60.0)))
        .layer(LayerKind::Pane),
    ))
}

#[test]
fn a_layer_inside_a_layer_that_grows_raises_the_outer_layer_s_content_number() {
    let mut app = started_app(growing_inner_layer, Size::new(100.0, 100.0));
    let before = content_numbers(&app.draw_frame(frame_at(0)));
    press_at(&mut app, 10, SHADE_AT);
    let after = content_numbers(&app.draw_frame(frame_at(20)));

    assert_eq!((before, after), (vec![8, 11, 10], vec![8, 19, 18]));
}
